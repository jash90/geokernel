//! Golden file model, parsing and validation.

use geo_kernel::{Kind, SplineFault};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub schema: u32,
    pub generator: String,
    pub upstream_commit: Option<String>,
    pub cases: Vec<Case>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub group: String,
    pub script: Vec<String>,
    pub view: Option<[f64; 6]>,
    pub steps: Vec<Step>,
    pub observe: Option<BTreeSet<String>>,
    pub snapshots: Vec<BTreeMap<String, Expected>>,
    pub cascell: Option<CasCell>,
    pub casview: Option<Vec<CasViewStep>>,
    pub spreadsheet: Option<Vec<SpreadsheetStep>>,
    /// Generator of the file this case came from. Filled by the loader.
    #[serde(skip)]
    pub generator: String,
    #[serde(skip)]
    schema: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadsheetStep {
    pub action: SpreadsheetAction,
    pub input: Option<String>,
    pub cell: Option<String>,
    pub target: Option<String>,
    pub observe: Option<BTreeSet<String>>,
    pub cells: BTreeMap<String, String>,
    pub outputs: BTreeMap<String, Expected>,
    pub view: Option<SpreadsheetViewSnapshot>,
    pub visible: Option<BTreeMap<String, bool>>,
    /// The flags each labelled object has set, from `observe_flags` on.
    pub flags: Option<BTreeMap<String, String>>,
    /// The cells in construction order, from `observe_order` on.
    pub order: Option<Vec<String>>,
    pub analysis: Option<SpreadsheetAnalysisSnapshot>,
    /// The fields of the toolbar modes and the block edits.
    #[serde(flatten)]
    pub sheet: crate::sheet::SheetFields,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadsheetAnalysisSnapshot {
    pub group_type: String,
    pub values: Vec<f64>,
    pub rows: Vec<SpreadsheetStatistic>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadsheetStatistic {
    pub id: String,
    pub command: String,
    pub value: Option<f64>,
    pub non_finite: Option<String>,
}

impl SpreadsheetStatistic {
    pub(crate) fn raw_value(&self) -> Option<f64> {
        match (self.value, self.non_finite.as_deref()) {
            (Some(value), None) if value.is_finite() => Some(value),
            (None, Some("NaN")) => Some(f64::NAN),
            (None, Some("Infinity")) => Some(f64::INFINITY),
            (None, Some("-Infinity")) => Some(f64::NEG_INFINITY),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadsheetViewSnapshot {
    pub show_grid: bool,
    pub first_column_width: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpreadsheetAction {
    Command,
    Reload,
    DegreeMode,
    EqualsRequired,
    Visibility,
    Show,
    Load,
    Edit,
    Drag,
    AnalyzeOneVariable,
    Create,
    Auto,
    AutoTarget,
    Delete,
    Cut,
    Copy,
    Paste,
    Import,
    Fill,
    InsertLeft,
    InsertRight,
    InsertAbove,
    InsertBelow,
    DeleteColumns,
    DeleteRows,
    Fix,
    Trace,
    TraceOption,
    TraceErase,
    TraceRemove,
    TracePause,
    TraceMove,
    TraceAnimate,
    Undo,
    Redo,
    /// Records the flags of the objects from here on.
    ObserveFlags,
    /// Records the order of the cells from here on.
    ObserveOrder,
    ShowObject,
    ShowLabel,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CasCell {
    pub input: String,
    pub output: String,
    pub latex: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CasViewStep {
    pub action: CasAction,
    /// One-based CAS table row number.
    pub row: usize,
    pub input: Option<String>,
    pub xml: Option<String>,
    pub repeat: Option<usize>,
    pub visible: Option<bool>,
    pub view_xml: Option<String>,
    pub rows: Vec<CasViewRow>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CasAction {
    Evaluate,
    Edit,
    Delete,
    Undo,
    Redo,
    Enter,
    StaticEdit,
    Load,
    Visibility,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CasViewRow {
    pub input: String,
    pub output: String,
    pub latex: String,
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Initial,
    ReloadGgb,
    SliderAnimation {
        label: String,
        options: AnimationOptions,
    },
    Append {
        line: String,
    },
    AnchorText {
        label: String,
        point: String,
    },
    Undo,
    Redo,
    Reload,
    Move {
        label: String,
        x: f64,
        y: f64,
        /// The exception the reference's update ended with.
        fault: Option<SplineFault>,
    },
    SetNumber {
        label: String,
        value: f64,
        fault: Option<SplineFault>,
    },
    Delete {
        label: String,
    },
    SetSliderBounds {
        label: String,
        min: f64,
        max: f64,
    },
    /// Whether intersections with the segment, ray, arc or sector may lie
    /// outside it.
    OutlyingIntersections {
        label: String,
        allowed: bool,
    },
    /// `error`: the kernel's exact failure, when the case asserts it.
    Reject {
        line: String,
        error: Option<String>,
    },
    Add {
        line: String,
    },
    Redefine {
        line: String,
    },
    /// Animation frames of the playing objects at the highest frame rate,
    /// or at `fps` (6 to 30) frames per second.
    Animate {
        frames: u32,
        fps: Option<f64>,
    },
    /// Animation properties of one object, as its properties dialog and the
    /// reader of a saved file set them; every property is optional.
    Animation {
        label: String,
        /// The saved code of the type.
        mode: Option<u8>,
        /// The speed: a number, a number object or an expression.
        speed: Option<String>,
        /// The increment; an undefined number makes it automatic.
        step: Option<String>,
        /// Whether a slider jumps to random values.
        random: Option<bool>,
        /// The seed of those values.
        seed: Option<i32>,
        playing: Option<bool>,
    },
    /// Attaches a GGB script to an object for an event.
    SetScript {
        label: String,
        event: String,
        text: String,
    },
    /// Whether the input box edits formulas (`GeoInputBox.setSymbolicMode`).
    SymbolicInput {
        label: String,
        on: bool,
    },
    /// A click on the object runs its click script; `reported`: the
    /// reference reported an error.
    Click {
        label: String,
        reported: bool,
    },
    /// A serialized formula committed by the symbolic editor.
    EditorSubmit {
        label: String,
        text: String,
        valid: bool,
    },
    /// Draft in the symbolic editor, with GeoInputBox.validate's two
    /// outputs and the result of dispatching EDITOR_KEY_TYPED.
    EditorKey {
        label: String,
        key: Option<String>,
        text: String,
        content: String,
        valid: bool,
        reported: bool,
    },
    /// The end of a drag of the object runs its drag-end script.
    DragEnd {
        label: String,
        reported: bool,
    },
    /// One command as a script of the document runs it.
    Run {
        line: String,
        reported: bool,
        /// The error the reference showed.
        message: Option<String>,
    },
    /// The presentation of an object, or of the view without a label.
    Look {
        label: Option<String>,
        seen: std::collections::BTreeMap<String, serde_json::Value>,
    },
}

/// Whether a script of the case can make, delete or rename objects.
fn runs_scripts(steps: &[Step]) -> bool {
    steps.iter().any(|step| {
        matches!(
            step,
            Step::Click { .. } | Step::DragEnd { .. } | Step::EditorKey { .. } | Step::Run { .. }
        )
    })
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimationOptions {
    pub step: Option<String>,
    pub speed: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    action: String,
    label: Option<String>,
    point: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    value: Option<f64>,
    infinity: Option<i8>,
    min: Option<f64>,
    max: Option<f64>,
    allowed: Option<bool>,
    line: Option<String>,
    error: Option<String>,
    reference_parse_error: Option<bool>,
    reference_fault: Option<String>,
    frames: Option<f64>,
    fps: Option<f64>,
    options: Option<AnimationOptions>,
    event: Option<String>,
    text: Option<String>,
    key: Option<String>,
    content: Option<String>,
    valid: Option<bool>,
    reported: Option<bool>,
    message: Option<String>,
    fields: Option<Vec<String>>,
    seen: Option<std::collections::BTreeMap<String, serde_json::Value>>,
    #[serde(rename = "type")]
    animation_type: Option<f64>,
    speed: Option<String>,
    step: Option<String>,
    random: Option<bool>,
    seed: Option<f64>,
    playing: Option<bool>,
    on: Option<bool>,
}

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let raw = RawStep::deserialize(d)?;
        let need = |name: &str| D::Error::custom(format!("step `{}` needs `{name}`", raw.action));
        if !matches!(
            raw.action.as_str(),
            "reject" | "add" | "redefine" | "append" | "run"
        ) && raw.line.is_some()
        {
            return Err(D::Error::custom(
                "only `add`, `append`, `reject`, `redefine` and `run` take `line`",
            ));
        }
        if !matches!(
            raw.action.as_str(),
            "click" | "drag_end" | "editor_key" | "run"
        ) && (raw.reported.is_some() || raw.message.is_some())
        {
            return Err(D::Error::custom(
                "only `click`, `drag_end`, `editor_key` and `run` take `reported` and `message`",
            ));
        }
        if raw.action != "set_script"
            && (raw.event.is_some()
                || !matches!(raw.action.as_str(), "editor_key" | "editor_submit")
                    && raw.text.is_some())
        {
            return Err(D::Error::custom("unexpected script event or text"));
        }
        if raw.action != "editor_key"
            && (raw.key.is_some()
                || raw.content.is_some()
                || raw.action != "editor_submit" && raw.valid.is_some())
        {
            return Err(D::Error::custom("unexpected editor validation data"));
        }
        if (raw.action == "symbolic_input") != raw.on.is_some() {
            return Err(D::Error::custom(
                "step `symbolic_input` and only it takes `on`",
            ));
        }
        if raw.action != "look" && (raw.fields.is_some() || raw.seen.is_some()) {
            return Err(D::Error::custom(
                "only step `look` takes `fields` and `seen`",
            ));
        }
        if raw.action != "reject" && raw.error.is_some() {
            return Err(D::Error::custom("only step `reject` takes `error`"));
        }
        if raw.action != "animate" && raw.fps.is_some() {
            return Err(D::Error::custom("only step `animate` takes `fps`"));
        }
        if raw.action != "animation"
            && (raw.animation_type.is_some()
                || raw.speed.is_some()
                || raw.step.is_some()
                || raw.random.is_some()
                || raw.seed.is_some()
                || raw.playing.is_some())
        {
            return Err(D::Error::custom(
                "only step `animation` takes `type`, `speed`, `step`, `random`, `seed` and `playing`",
            ));
        }
        if raw.action != "set_number" && raw.infinity.is_some() {
            return Err(D::Error::custom("only `set_number` takes `infinity`"));
        }
        if raw.action != "set_slider_bounds" && (raw.min.is_some() || raw.max.is_some()) {
            return Err(D::Error::custom(
                "only step `set_slider_bounds` takes `min` and `max`",
            ));
        }
        if raw.action != "animate" && raw.frames.is_some() {
            return Err(D::Error::custom("only step `animate` takes `frames`"));
        }
        if raw.action != "move" && raw.reference_parse_error.is_some() {
            return Err(D::Error::custom(
                "only step `move` records a reference parse error",
            ));
        }
        if !matches!(raw.action.as_str(), "move" | "set_number") && raw.reference_fault.is_some() {
            return Err(D::Error::custom(
                "only steps `move` and `set_number` record a reference fault",
            ));
        }
        let fault = match raw.reference_fault.as_deref() {
            None => None,
            Some("ArrayIndexOutOfBoundsException") => Some(SplineFault::IndexOutOfBounds),
            Some("NegativeArraySizeException") => Some(SplineFault::NegativeArraySize),
            Some(other) => {
                return Err(D::Error::custom(format!(
                    "unknown reference fault `{other}`"
                )))
            }
        };
        if raw.action != "slider_animation" && raw.options.is_some() {
            return Err(D::Error::custom(
                "only step `slider_animation` takes `options`",
            ));
        }
        if raw.action != "outlying_intersections" && raw.allowed.is_some() {
            return Err(D::Error::custom(
                "only step `outlying_intersections` takes `allowed`",
            ));
        }
        if raw.action != "anchor_text" && raw.point.is_some() {
            return Err(D::Error::custom("only `anchor_text` takes `point`"));
        }
        match raw.action.as_str() {
            "initial" | "reload_ggb" | "undo" | "redo" | "reload" => {
                if raw.label.is_some() || raw.x.is_some() || raw.y.is_some() || raw.value.is_some()
                {
                    return Err(D::Error::custom(format!(
                        "step `{}` takes no fields",
                        raw.action
                    )));
                }
                Ok(match raw.action.as_str() {
                    "reload_ggb" => Step::ReloadGgb,
                    "undo" => Step::Undo,
                    "redo" => Step::Redo,
                    "reload" => Step::Reload,
                    _ => Step::Initial,
                })
            }
            "slider_animation" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `slider_animation` takes only `label` and `options`",
                    ));
                }
                Ok(Step::SliderAnimation {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    options: raw.options.ok_or_else(|| need("options"))?,
                })
            }
            "anchor_text" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `anchor_text` takes only `label` and `point`",
                    ));
                }
                Ok(Step::AnchorText {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    point: raw.point.ok_or_else(|| need("point"))?,
                })
            }
            "move" => {
                if raw.value.is_some() {
                    return Err(D::Error::custom("step `move` takes no `value`"));
                }
                Ok(Step::Move {
                    label: raw.label.clone().ok_or_else(|| need("label"))?,
                    x: raw.x.ok_or_else(|| need("x"))?,
                    y: raw.y.ok_or_else(|| need("y"))?,
                    fault,
                })
            }
            "set_number" => {
                if raw.x.is_some() || raw.y.is_some() {
                    return Err(D::Error::custom("step `set_number` takes no `x`/`y`"));
                }
                let value = match (raw.value, raw.infinity) {
                    (Some(value), None) => value,
                    (None, Some(1)) => f64::INFINITY,
                    (None, Some(-1)) => f64::NEG_INFINITY,
                    _ => return Err(D::Error::custom("expected a value or a signed infinity")),
                };
                Ok(Step::SetNumber {
                    label: raw.label.clone().ok_or_else(|| need("label"))?,
                    value,
                    fault,
                })
            }
            "delete" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom("step `delete` takes only `label`"));
                }
                Ok(Step::Delete {
                    label: raw.label.ok_or_else(|| need("label"))?,
                })
            }
            "set_slider_bounds" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `set_slider_bounds` takes only `label`, `min` and `max`",
                    ));
                }
                Ok(Step::SetSliderBounds {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    min: raw.min.ok_or_else(|| need("min"))?,
                    max: raw.max.ok_or_else(|| need("max"))?,
                })
            }
            "outlying_intersections" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `outlying_intersections` takes only `label` and `allowed`",
                    ));
                }
                Ok(Step::OutlyingIntersections {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    allowed: raw.allowed.ok_or_else(|| need("allowed"))?,
                })
            }
            "reject" | "add" | "redefine" | "append" => {
                if raw.label.is_some() || raw.x.is_some() || raw.y.is_some() || raw.value.is_some()
                {
                    return Err(D::Error::custom(format!(
                        "step `{}` takes only `line`",
                        raw.action
                    )));
                }
                let line = raw.line.ok_or_else(|| need("line"))?;
                if raw.action == "reject" {
                    Ok(Step::Reject {
                        line,
                        error: raw.error,
                    })
                } else if raw.action == "append" {
                    Ok(Step::Append { line })
                } else if raw.action == "add" {
                    Ok(Step::Add { line })
                } else {
                    Ok(Step::Redefine { line })
                }
            }
            "symbolic_input" => Ok(Step::SymbolicInput {
                label: raw.label.ok_or_else(|| need("label"))?,
                on: raw.on.ok_or_else(|| need("on"))?,
            }),
            "set_script" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `set_script` takes only `label`, `event` and `text`",
                    ));
                }
                let event = raw.event.ok_or_else(|| need("event"))?;
                if !matches!(event.as_str(), "click" | "update" | "dragEnd" | "change") {
                    return Err(D::Error::custom(
                        "step `set_script` needs event `click`, `update`, `dragEnd` or `change`",
                    ));
                }
                Ok(Step::SetScript {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    event,
                    text: raw.text.ok_or_else(|| need("text"))?,
                })
            }
            "editor_submit" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "unexpected coordinates or value for editor_submit",
                    ));
                }
                Ok(Step::EditorSubmit {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    text: raw.text.ok_or_else(|| need("text"))?,
                    valid: raw.valid.ok_or_else(|| need("valid"))?,
                })
            }
            "editor_key" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "unexpected coordinates or value for editor_key",
                    ));
                }
                // The window tests feed the physical keys from the same
                // recording. Replay here begins with the resulting draft.
                if let Some(key) = raw.key.as_deref() {
                    if key.chars().count() != 1
                        && !matches!(key, "Left" | "Right" | "Backspace" | "Delete")
                    {
                        return Err(D::Error::custom("unknown physical editor key"));
                    }
                }
                Ok(Step::EditorKey {
                    key: raw.key,
                    label: raw.label.ok_or_else(|| need("label"))?,
                    text: raw.text.ok_or_else(|| need("text"))?,
                    content: raw.content.ok_or_else(|| need("content"))?,
                    valid: raw.valid.ok_or_else(|| need("valid"))?,
                    reported: raw.reported.ok_or_else(|| need("reported"))?,
                })
            }
            action @ ("click" | "drag_end") => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(format!(
                        "step `{action}` takes only `label`"
                    )));
                }
                let label = raw.label.ok_or_else(|| need("label"))?;
                let reported = raw.reported.ok_or_else(|| need("reported"))?;
                Ok(if action == "click" {
                    Step::Click { label, reported }
                } else {
                    Step::DragEnd { label, reported }
                })
            }
            "run" => {
                if raw.label.is_some() || raw.x.is_some() || raw.y.is_some() || raw.value.is_some()
                {
                    return Err(D::Error::custom("step `run` takes only `line`"));
                }
                Ok(Step::Run {
                    line: raw.line.ok_or_else(|| need("line"))?,
                    reported: raw.reported.ok_or_else(|| need("reported"))?,
                    message: raw.message,
                })
            }
            "look" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `look` takes only `label`, `fields` and `seen`",
                    ));
                }
                let fields = raw.fields.ok_or_else(|| need("fields"))?;
                let seen = raw.seen.ok_or_else(|| need("seen"))?;
                if fields.is_empty()
                    || fields.len() != seen.len()
                    || fields.iter().any(|name| !seen.contains_key(name))
                {
                    return Err(D::Error::custom(
                        "step `look` needs one value for each field",
                    ));
                }
                Ok(Step::Look {
                    label: raw.label,
                    seen,
                })
            }
            "animate" => {
                if raw.label.is_some() || raw.x.is_some() || raw.y.is_some() || raw.value.is_some()
                {
                    return Err(D::Error::custom("step `animate` takes only `frames`"));
                }
                let frames = raw.frames.ok_or_else(|| need("frames"))?;
                if frames.fract() != 0.0 || !(1.0..=10_000.0).contains(&frames) {
                    return Err(D::Error::custom("step `animate` needs 1 to 10000 frames"));
                }
                let fps = match raw.fps {
                    None => None,
                    Some(fps) if (6.0..=30.0).contains(&fps) => Some(fps),
                    Some(_) => {
                        return Err(D::Error::custom(
                            "step `animate` needs a frame rate from 6 to 30",
                        ));
                    }
                };
                Ok(Step::Animate {
                    frames: frames as u32,
                    fps,
                })
            }
            "animation" => {
                if raw.x.is_some() || raw.y.is_some() || raw.value.is_some() {
                    return Err(D::Error::custom(
                        "step `animation` takes only `label`, `type`, `speed`, `step`, \
                         `random`, `seed` and `playing`",
                    ));
                }
                let whole = |value: f64, name: &str| -> Result<i64, D::Error> {
                    if value.fract() != 0.0 {
                        return Err(D::Error::custom(format!(
                            "step `animation` needs a whole `{name}`"
                        )));
                    }
                    Ok(value as i64)
                };
                let mode = match raw.animation_type {
                    None => None,
                    Some(code) => Some(u8::try_from(whole(code, "type")?).map_err(|_| {
                        D::Error::custom("step `animation` needs a type code from 0 to 255")
                    })?),
                };
                let seed = match raw.seed {
                    None => None,
                    Some(seed) => Some(i32::try_from(whole(seed, "seed")?).map_err(|_| {
                        D::Error::custom("step `animation` needs a seed that fits an int")
                    })?),
                };
                Ok(Step::Animation {
                    label: raw.label.ok_or_else(|| need("label"))?,
                    mode,
                    speed: raw.speed,
                    step: raw.step,
                    random: raw.random,
                    seed,
                    playing: raw.playing,
                })
            }
            other => Err(D::Error::custom(format!("unknown action `{other}`"))),
        }
    }
}

/// An object as recorded in a snapshot.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawObject")]
pub struct Expected {
    pub kind: Kind,
    /// `None` when the object is undefined.
    pub data: Option<ExpectedData>,
    /// A number recorded when the file format also encoded angles as numbers.
    pub(crate) legacy_angle_number: bool,
}

impl Expected {
    fn set_encoding(&mut self, encoding: Encoding) -> Result<(), String> {
        if !encoding.signed_samples && self.records_signed_samples() {
            return Err("signed infinite samples require schema 4".into());
        }
        if !encoding.infinite_lines && self.records_infinite_line() {
            return Err("an infinite line coefficient requires schema 5".into());
        }
        if encoding.signed_samples {
            if let Some(ExpectedData::Curve { samples, .. }) = &self.data {
                if samples.iter().any(|s| s.1.is_none()) {
                    return Err("a schema 4 curve sample needs its coordinate pair".into());
                }
            }
        }
        self.legacy_angle_number = encoding.angles_as_numbers && self.kind == Kind::Number;
        if let Some(ExpectedData::List(elements)) = &mut self.data {
            for element in elements {
                element.set_encoding(encoding)?;
            }
        }
        Ok(())
    }

    /// Whether a line carries an infinite coefficient (schema 5).
    fn records_infinite_line(&self) -> bool {
        matches!(&self.data, Some(ExpectedData::Line { a, b, c })
            if [a, b, c].iter().any(|v| v.is_infinite()))
    }

    /// Whether a sample, pie fraction or curve or locus coordinate carries
    /// the schema 4 encoding: a signed infinity, or a single null coordinate.
    fn records_signed_samples(&self) -> bool {
        let infinite = |v: &Option<f64>| v.is_some_and(f64::is_infinite);
        let nonfinite =
            |p: &Option<(f64, f64)>| p.is_some_and(|(x, y)| !x.is_finite() || !y.is_finite());
        match &self.data {
            Some(ExpectedData::Function { samples }) => samples.iter().any(infinite),
            Some(ExpectedData::Residual { samples, .. }) => samples.iter().any(infinite),
            Some(ExpectedData::FunctionNVar(samples)) => samples.iter().any(|s| infinite(&s.2)),
            Some(ExpectedData::Curve { samples, .. }) => samples.iter().any(|s| nonfinite(&s.1)),
            Some(ExpectedData::Pie { fractions, .. }) => fractions.iter().any(infinite),
            // the harness writes each locus coordinate on its own in every
            // schema, so a single null (NaN) is legacy output too
            Some(ExpectedData::Locus(points)) => points
                .iter()
                .any(|p| p.0.is_some_and(|(x, y)| x.is_infinite() || y.is_infinite())),
            Some(ExpectedData::List(elements)) => elements.iter().any(Self::records_signed_samples),
            _ => false,
        }
    }
}

/// What a schema version leaves out of a recorded number.
#[derive(Debug, Clone, Copy)]
struct Encoding {
    /// Angles are recorded as numbers (schema 1).
    angles_as_numbers: bool,
    /// Samples, pie fractions and curve and locus coordinates record the
    /// sign of an infinity, and `null` there means NaN only (schema 4).
    /// Before, `null` stood for any value that is not finite.
    signed_samples: bool,
    /// A line coefficient may be a signed infinity (schema 5). Before, such
    /// a line was recorded as undefined.
    infinite_lines: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExpectedData {
    Residual {
        samples: [Option<f64>; 5],
        equation: String,
        input_form: bool,
    },
    Implicit {
        coefficients: Vec<Vec<f64>>,
        equation: String,
        input_form: bool,
    },
    Point {
        x: f64,
        y: f64,
    },
    Line {
        a: f64,
        b: f64,
        c: f64,
    },
    Segment {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Number(f64),
    Image,
    Button,
    Curve {
        start: f64,
        end: f64,
        samples: Vec<CurveSample>,
    },
    Vector {
        x: f64,
        y: f64,
    },
    /// The value of a boolean.
    Bool(bool),
    /// Start point `(x, y)` and raw line coefficients.
    Ray {
        x: f64,
        y: f64,
        a: f64,
        b: f64,
        c: f64,
    },
    /// The values at [`SAMPLE_XS`], in that order; `None` where GeoGebra's
    /// value is NaN (schema 4) or not finite (earlier schemas).
    Function {
        samples: Vec<Option<f64>>,
    },
    Text(String),
    Pie {
        center: (f64, f64),
        radius: f64,
        fractions: Vec<Option<f64>>,
    },
    Relation(Vec<String>),
    /// Two-coordinate values of an equation side.
    FunctionNVar(Vec<(f64, f64, Option<f64>)>),
    /// Vertices in order, area (never negative) and signed area (positive
    /// counter-clockwise).
    Polygon {
        vertices: Vec<(f64, f64)>,
        area: f64,
        signed_area: f64,
    },
    /// Vertices in order, `None` for an undefined point, and length.
    PolyLine {
        vertices: Vec<Option<(f64, f64)>>,
        length: f64,
    },
    /// The elements in order, each recorded like an object.
    List(Vec<Expected>),
    /// The points of a locus in order.
    Locus(Vec<LocusPoint>),
    /// The points of a pen stroke in order.
    Stroke(Vec<StrokePoint>),
    /// A general conic: its type name (`ConicType::name`), its raw matrix
    /// `[A00, A11, A22, A01, A02, A12]` and the parts its type records.
    Conic {
        conic_type: String,
        matrix: [f64; 6],
        parts: ConicParts,
    },
    /// An arc or sector: its value (arc length or area), the type name of
    /// its conic, its orientation (`true` positive) where recorded, and the
    /// numbers of a part of a circle or ellipse.
    Arc {
        value: f64,
        conic_type: String,
        orientation: Option<bool>,
        curve: Option<ArcCurve>,
    },
}

/// A curve parameter and its coordinates. Before schema 4 the pair is `None`
/// when either coordinate is not finite; from schema 4 it is always present,
/// with NaN for a `null` coordinate and the recorded sign of an infinity.
pub type CurveSample = (f64, Option<(f64, f64)>);

/// A point of a locus: `(x, y)`, `None` for an undefined point, and whether
/// it is joined to the point before it.
pub type LocusPoint = (Option<(f64, f64)>, bool);

/// A point of a pen stroke: `x` (`None` at a subpath break), `y` (`None`
/// when not finite) and its segment code (0 line, 1 move, 3 end of a cubic
/// piece, 4 control point).
pub type StrokePoint = (Option<f64>, Option<f64>, u8);

/// What an arc or sector of a circle or ellipse records besides its value
/// (`golden/SCHEMA.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct ArcCurve {
    pub start: f64,
    pub end: f64,
    pub arc_length: f64,
    pub area: f64,
    pub midpoint: (f64, f64),
    pub half_axes: (f64, f64),
    pub eigenvectors: [(f64, f64); 2],
}

/// The parts of a general conic that its type records (`golden/SCHEMA.md`).
#[derive(Debug, Clone, PartialEq)]
pub enum ConicParts {
    /// A circle, an ellipse or a hyperbola.
    Central {
        midpoint: (f64, f64),
        half_axes: (f64, f64),
        eigenvectors: [(f64, f64); 2],
    },
    Parabola {
        vertex: (f64, f64),
        p: f64,
        eigenvectors: [(f64, f64); 2],
    },
    SinglePoint {
        point: (f64, f64),
    },
    /// Intersecting, parallel or double lines, raw `[x, y, z]` in GeoGebra's order.
    Lines {
        lines: [[f64; 3]; 2],
    },
    /// An empty conic: the matrix only.
    Empty,
}

/// A list of exactly `N` numbers.
fn numbers<const N: usize>(name: &str, v: &serde_json::Value) -> Result<[f64; N], String> {
    let list = v
        .as_array()
        .filter(|l| l.len() == N)
        .ok_or_else(|| format!("`{name}` must be a list of {N} numbers, got {v}"))?;
    let mut out = [0.0; N];
    for (slot, x) in out.iter_mut().zip(list) {
        *slot = number(name, x)?;
    }
    Ok(out)
}

fn pair(name: &str, v: &serde_json::Value) -> Result<(f64, f64), String> {
    let [x, y] = numbers::<2>(name, v)?;
    Ok((x, y))
}

fn pairs(name: &str, v: &serde_json::Value) -> Result<[(f64, f64); 2], String> {
    match v.as_array().map(Vec::as_slice) {
        Some([a, b]) => Ok([pair(name, a)?, pair(name, b)?]),
        _ => Err(format!("`{name}` must be two pairs, got {v}")),
    }
}

/// The data of a defined conic: the fields its type needs, exactly.
fn conic_data(raw: &RawObject) -> Result<ExpectedData, String> {
    let conic_type = raw
        .fields
        .get("conic_type")
        .and_then(|v| v.as_str())
        .ok_or("a defined conic needs a `conic_type` name")?
        .to_string();
    let parts: &[&str] = match conic_type.as_str() {
        "circle" | "ellipse" | "hyperbola" => &["midpoint", "half_axes", "eigenvectors"],
        "parabola" => &["vertex", "p", "eigenvectors"],
        "single_point" => &["point"],
        "intersecting_lines" | "parallel_lines" | "double_line" => &["lines"],
        "empty" => &[],
        other => return Err(format!("unknown conic type `{other}`")),
    };
    let mut expected: BTreeSet<&str> = parts.iter().copied().collect();
    expected.insert("conic_type");
    expected.insert("matrix");
    let got: BTreeSet<&str> = raw.fields.keys().map(String::as_str).collect();
    if expected != got {
        return Err(format!(
            "defined {conic_type} conic must carry exactly {expected:?}, got {got:?}"
        ));
    }
    let f = |n: &str| &raw.fields[n];
    let parts = match conic_type.as_str() {
        "circle" | "ellipse" | "hyperbola" => ConicParts::Central {
            midpoint: pair("midpoint", f("midpoint"))?,
            half_axes: pair("half_axes", f("half_axes"))?,
            eigenvectors: pairs("eigenvectors", f("eigenvectors"))?,
        },
        "parabola" => ConicParts::Parabola {
            vertex: pair("vertex", f("vertex"))?,
            p: number("p", f("p"))?,
            eigenvectors: pairs("eigenvectors", f("eigenvectors"))?,
        },
        "single_point" => ConicParts::SinglePoint {
            point: pair("point", f("point"))?,
        },
        "empty" => ConicParts::Empty,
        _ => match f("lines").as_array().map(Vec::as_slice) {
            Some([a, b]) => ConicParts::Lines {
                lines: [numbers::<3>("lines", a)?, numbers::<3>("lines", b)?],
            },
            _ => return Err(format!("`lines` must be two triples, got {}", f("lines"))),
        },
    };
    Ok(ExpectedData::Conic {
        conic_type,
        matrix: numbers::<6>("matrix", f("matrix"))?,
        parts,
    })
}

/// The fields of a defined arc or sector, which depend on its conic type.
fn arc_data(raw: &RawObject) -> Result<ExpectedData, String> {
    let conic_type = raw
        .fields
        .get("conic_type")
        .and_then(|v| v.as_str())
        .ok_or("a defined arc or sector needs a `conic_type` name")?
        .to_string();
    let names: &[&str] = match conic_type.as_str() {
        "circle" | "ellipse" => &[
            "value",
            "conic_type",
            "orientation",
            "start",
            "end",
            "arc_length",
            "area",
            "midpoint",
            "half_axes",
            "eigenvectors",
        ],
        "parallel_lines" => &["value", "conic_type", "orientation"],
        "single_point" => &["value", "conic_type"],
        other => return Err(format!("unknown conic type of a part `{other}`")),
    };
    let expected: BTreeSet<&str> = names.iter().copied().collect();
    let got: BTreeSet<&str> = raw.fields.keys().map(String::as_str).collect();
    if expected != got {
        return Err(format!(
            "defined {} of a {conic_type} must carry exactly {expected:?}, got {got:?}",
            raw.ty
        ));
    }
    let f = |n: &str| &raw.fields[n];
    let orientation = match raw.fields.get("orientation") {
        None => None,
        Some(v) => match v.as_str() {
            Some("positive") => Some(true),
            Some("negative") => Some(false),
            _ => {
                return Err(format!(
                    "`orientation` must be positive or negative, got {v}"
                ))
            }
        },
    };
    let curve = if names.contains(&"start") {
        Some(ArcCurve {
            start: number("start", f("start"))?,
            end: number("end", f("end"))?,
            arc_length: number("arc_length", f("arc_length"))?,
            area: number("area", f("area"))?,
            midpoint: pair("midpoint", f("midpoint"))?,
            half_axes: pair("half_axes", f("half_axes"))?,
            eigenvectors: pairs("eigenvectors", f("eigenvectors"))?,
        })
    } else {
        None
    };
    Ok(ExpectedData::Arc {
        value: number("value", f("value"))?,
        conic_type,
        orientation,
        curve,
    })
}

/// Where a function is sampled (`golden/SCHEMA.md`).
pub const SAMPLE_XS: [f64; 11] = [-8.0, -4.0, -2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0, 4.0, 8.0];

#[derive(Deserialize)]
struct RawObject {
    #[serde(rename = "type")]
    ty: String,
    defined: bool,
    /// Only for a function: `[x, y]` pairs, `y` a sample value (see
    /// [`sample_value`]).
    samples: Option<Vec<(f64, serde_json::Value)>>,
    samples_xy: Option<Vec<(f64, f64, serde_json::Value)>>,
    samples_curve: Option<Vec<(f64, serde_json::Value)>>,
    #[serde(flatten)]
    fields: BTreeMap<String, serde_json::Value>,
}

/// A sampled value: a number, `null`, or the sign of an infinity written
/// `{"infinity": 1}` or `-1` (schema 4, checked by [`Expected::set_encoding`]).
fn sample_value(v: &serde_json::Value) -> Result<Option<f64>, String> {
    if v.is_null() {
        return Ok(None);
    }
    if let Some(n) = v.as_f64() {
        return Ok(Some(n));
    }
    match v.as_object() {
        Some(o) if o.len() == 1 => match o.get("infinity").and_then(serde_json::Value::as_i64) {
            Some(1) => Ok(Some(f64::INFINITY)),
            Some(-1) => Ok(Some(f64::NEG_INFINITY)),
            _ => Err(format!("a sample's `infinity` must be 1 or -1, got {v}")),
        },
        _ => Err(format!(
            "a sample must be a number, null or a signed infinity, got {v}"
        )),
    }
}

/// A curve sample: `null` (before schema 4, a coordinate that is not
/// finite), or `[x, y]` whose coordinates are sample values, NaN for `null`.
fn curve_sample(t: f64, v: &serde_json::Value) -> Result<CurveSample, String> {
    if v.is_null() {
        return Ok((t, None));
    }
    match v.as_array().map(Vec::as_slice) {
        Some([x, y]) => {
            let coordinate = |c| sample_value(c).map(|c| c.unwrap_or(f64::NAN));
            Ok((t, Some((coordinate(x)?, coordinate(y)?))))
        }
        _ => Err(format!("a curve sample must be null or [x, y], got {v}")),
    }
}

/// Whether two lists of numbers have the same bits, so -0 differs from +0.
fn same_bits(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.to_bits() == q.to_bits())
}

/// Where the harness samples a curve: these fractions of its parameter
/// interval, each parameter computed as `start + (end - start) * fraction`.
const CURVE_FRACTIONS: [f64; 7] = [0.0, 0.125, 0.25, 0.5, 0.75, 0.875, 1.0];

/// Checks that curve samples sit exactly at the harness's parameters.
fn check_curve_parameters(start: f64, end: f64, samples: &[CurveSample]) -> Result<(), String> {
    if samples.is_empty() {
        return Ok(());
    }
    let want: Vec<f64> = CURVE_FRACTIONS
        .iter()
        .map(|fraction| start + (end - start) * fraction)
        .collect();
    let got: Vec<f64> = samples.iter().map(|s| s.0).collect();
    if same_bits(&want, &got) {
        Ok(())
    } else {
        Err(format!("curve samples must be at {want:?}, got {got:?}"))
    }
}

/// A number field.
fn number(name: &str, v: &serde_json::Value) -> Result<f64, String> {
    v.as_f64()
        .ok_or_else(|| format!("field `{name}` must be a number, got {v}"))
}

/// A line coefficient: a number, or from schema 5 the sign of an infinity
/// (checked by [`Expected::set_encoding`]).
fn line_coefficient(name: &str, v: &serde_json::Value) -> Result<f64, String> {
    match sample_value(v) {
        Ok(Some(value)) => Ok(value),
        _ => Err(format!(
            "field `{name}` must be a number or a signed infinity, got {v}"
        )),
    }
}

/// A vertex `[x, y]`; `None` for `null` when `holes` allows it.
fn vertex(v: &serde_json::Value, holes: bool) -> Result<Option<(f64, f64)>, String> {
    if v.is_null() && holes {
        return Ok(None);
    }
    match v.as_array().map(Vec::as_slice) {
        Some([x, y]) => Ok(Some((number("x", x)?, number("y", y)?))),
        _ => Err(format!("a vertex must be [x, y], got {v}")),
    }
}

/// A list of vertices.
fn vertices(v: &serde_json::Value, holes: bool) -> Result<Vec<Option<(f64, f64)>>, String> {
    v.as_array()
        .ok_or_else(|| format!("`vertices` must be a list, got {v}"))?
        .iter()
        .map(|p| vertex(p, holes))
        .collect()
}

/// The points of a locus: `[x, y, lineTo]` each, `x` and `y` both null for
/// an undefined point.
fn locus_points(v: &serde_json::Value) -> Result<Vec<LocusPoint>, String> {
    v.as_array()
        .ok_or_else(|| format!("`points` must be a list, got {v}"))?
        .iter()
        .map(|p| match p.as_array().map(Vec::as_slice) {
            Some([x, y, line_to]) => {
                let line_to = line_to
                    .as_bool()
                    .ok_or_else(|| format!("a locus point needs a boolean lineTo, got {p}"))?;
                // a single `null` coordinate is NaN, which only schema 4
                // writes (checked by `Expected::set_encoding`)
                let at = match (sample_value(x)?, sample_value(y)?) {
                    (None, None) => None,
                    (x, y) => Some((x.unwrap_or(f64::NAN), y.unwrap_or(f64::NAN))),
                };
                Ok((at, line_to))
            }
            _ => Err(format!("a locus point must be [x, y, lineTo], got {p}")),
        })
        .collect()
}

/// The points of a pen stroke: `[x, y, code]` each, `x` null at a break.
fn stroke_points(v: &serde_json::Value) -> Result<Vec<StrokePoint>, String> {
    v.as_array()
        .ok_or_else(|| format!("`points` must be a list, got {v}"))?
        .iter()
        .map(|p| match p.as_array().map(Vec::as_slice) {
            Some([x, y, code]) => {
                let code = code
                    .as_u64()
                    .and_then(|c| u8::try_from(c).ok())
                    .filter(|c| matches!(c, 0 | 1 | 3 | 4))
                    .ok_or_else(|| format!("a stroke point needs a segment code, got {p}"))?;
                let coordinate = |name, v: &serde_json::Value| {
                    if v.is_null() {
                        Ok(None)
                    } else {
                        number(name, v).map(Some)
                    }
                };
                let (x, y) = (coordinate("x", x)?, coordinate("y", y)?);
                if x.is_none() && (y.is_some() || code != 0) {
                    return Err(format!("a stroke break must be [null, null, 0], got {p}"));
                }
                Ok((x, y, code))
            }
            _ => Err(format!("a stroke point must be [x, y, code], got {p}")),
        })
        .collect()
}

/// The samples of a defined function: exactly one per [`SAMPLE_XS`], in order.
fn function_samples(raw: &RawObject) -> Result<ExpectedData, String> {
    if !raw.fields.is_empty() {
        return Err("a function carries no numeric fields".into());
    }
    let pairs = raw
        .samples
        .as_ref()
        .ok_or("defined function needs `samples`")?;
    let xs: Vec<f64> = pairs.iter().map(|p| p.0).collect();
    // bit for bit: a sample at -0 would be another sample than at +0
    if !same_bits(&xs, &SAMPLE_XS) {
        return Err(format!(
            "function samples must be at {SAMPLE_XS:?}, got {xs:?}"
        ));
    }
    Ok(ExpectedData::Function {
        samples: pairs
            .iter()
            .map(|p| sample_value(&p.1))
            .collect::<Result<_, _>>()?,
    })
}

impl TryFrom<RawObject> for Expected {
    type Error = String;

    fn try_from(raw: RawObject) -> Result<Self, String> {
        let (kind, names): (Kind, &[&str]) = match raw.ty.as_str() {
            "point" => (Kind::Point, &["x", "y"]),
            "line" => (Kind::Line, &["a", "b", "c"]),
            "segment" => (Kind::Segment, &["x1", "y1", "x2", "y2"]),
            "circle" => (Kind::Circle, &["cx", "cy", "r"]),
            "number" => (Kind::Number, &["value"]),
            "angle" => (Kind::Angle, &["value"]),
            "vector" => (Kind::Vector, &["x", "y"]),
            "ray" => (Kind::Ray, &["x", "y", "a", "b", "c"]),
            "boolean" => (Kind::Boolean, &["value"]),
            "function" => (Kind::Function, &[]),
            "function_nvar" => (Kind::FunctionNVar, &[]),
            "text" => (Kind::Text, &["text"]),
            "input_box" => (Kind::InputBox, &["text"]),
            "image" => (Kind::Image, &[]),
            "button" => (Kind::Button, &[]),
            "relation" => (Kind::Text, &["reports"]),
            "polygon" => (Kind::Polygon, &["vertices", "area", "signed_area"]),
            "piechart" => (Kind::PieChart, &["center", "radius", "fractions"]),
            "polyline" => (Kind::PolyLine, &["vertices", "length"]),
            "list" => (Kind::List, &["elements"]),
            "conic" => (Kind::Conic, &[]),
            "arc" => (Kind::Arc, &[]),
            "sector" => (Kind::Sector, &[]),
            "locus" => (Kind::Locus, &["points"]),
            "stroke" => (Kind::PenStroke, &["points"]),
            "implicit" => (
                Kind::ImplicitCurve,
                &["coefficients", "equation", "input_form"],
            ),
            "curve" => (Kind::Curve, &["start", "end"]),
            other => return Err(format!("unknown object type `{other}`")),
        };
        if raw.samples.is_some() && (kind != Kind::Function || !raw.defined) {
            return Err(format!(
                "only a defined function carries samples, not this {}",
                raw.ty
            ));
        }
        if raw.samples_xy.is_some() && (kind != Kind::FunctionNVar || !raw.defined) {
            return Err("only a defined two-variable function carries samples_xy".into());
        }
        if raw.samples_curve.is_some() && (kind != Kind::Curve || !raw.defined) {
            return Err("only a defined curve carries samples_curve".into());
        }
        if !raw.defined {
            if !raw.fields.is_empty() {
                return Err(format!("undefined {} carries numeric fields", raw.ty));
            }
            return Ok(Expected {
                kind,
                data: None,
                legacy_angle_number: false,
            });
        }
        if kind == Kind::Function {
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(function_samples(&raw)?),
            });
        }
        if kind == Kind::FunctionNVar {
            let samples = raw
                .samples_xy
                .ok_or("defined two-variable function needs samples_xy")?
                .iter()
                .map(|(x, y, v)| Ok((*x, *y, sample_value(v)?)))
                .collect::<Result<Vec<_>, String>>()?;
            if !raw.fields.is_empty()
                || samples.len() != SAMPLE_XS.len()
                || samples
                    .iter()
                    .zip(SAMPLE_XS)
                    .any(|(&(x, y, _), want_x)| !same_bits(&[x, y], &[want_x, 1.0 - 2.0 * want_x]))
            {
                return Err("unexpected two-variable function samples".into());
            }
            return Ok(Expected {
                kind,
                data: Some(ExpectedData::FunctionNVar(samples)),
                legacy_angle_number: false,
            });
        }
        if kind == Kind::ImplicitCurve {
            let field = |name| {
                raw.fields
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("missing {name}"))
            };
            let equation = serde_json::from_value(field("equation")?).map_err(|e| e.to_string())?;
            let input_form =
                serde_json::from_value(field("input_form")?).map_err(|e| e.to_string())?;
            let data = if let Some(residual) = raw.fields.get("residual") {
                if raw.fields.contains_key("coefficients") {
                    return Err("implicit equation carries both coefficients and residual".into());
                }
                let samples = residual
                    .as_array()
                    .filter(|s| s.len() == 5)
                    .ok_or("expected five samples of an implicit equation")?;
                let mut values = [None; 5];
                for (value, sample) in values.iter_mut().zip(samples) {
                    *value = sample_value(sample)?;
                }
                ExpectedData::Residual {
                    samples: values,
                    equation,
                    input_form,
                }
            } else {
                let coefficients =
                    serde_json::from_value(field("coefficients")?).map_err(|e| e.to_string())?;
                ExpectedData::Implicit {
                    coefficients,
                    equation,
                    input_form,
                }
            };
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(data),
            });
        }
        if kind == Kind::Conic {
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(conic_data(&raw)?),
            });
        }
        if matches!(kind, Kind::Arc | Kind::Sector) {
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(arc_data(&raw)?),
            });
        }
        let got: BTreeSet<&str> = raw.fields.keys().map(String::as_str).collect();
        // Schema 3: a number that is infinite in GeoGebra is defined and
        // carries the sign of its infinity in place of a value.
        if kind == Kind::Number && got.len() == 1 && got.contains("infinity") {
            let value = match raw.fields["infinity"].as_i64() {
                Some(1) => f64::INFINITY,
                Some(-1) => f64::NEG_INFINITY,
                _ => return Err("a number's `infinity` must be 1 or -1".into()),
            };
            return Ok(Expected {
                kind,
                data: Some(ExpectedData::Number(value)),
                legacy_angle_number: false,
            });
        }
        let expected: BTreeSet<&str> = names.iter().copied().collect();
        if expected != got {
            return Err(format!(
                "defined {} must carry exactly {names:?}, got {got:?}",
                raw.ty
            ));
        }
        if raw.ty == "relation" {
            let reports = serde_json::from_value(raw.fields["reports"].clone())
                .map_err(|e| format!("invalid relation reports: {e}"))?;
            return Ok(Expected {
                kind,
                data: Some(ExpectedData::Relation(reports)),
                legacy_angle_number: false,
            });
        }
        if matches!(kind, Kind::Text | Kind::InputBox) {
            let text = raw.fields["text"]
                .as_str()
                .ok_or("a text's content must be a string")?;
            return Ok(Expected {
                kind,
                data: Some(ExpectedData::Text(text.to_owned())),
                legacy_angle_number: false,
            });
        }
        if kind == Kind::Boolean {
            return match raw.fields["value"].as_bool() {
                Some(b) => Ok(Expected {
                    legacy_angle_number: false,
                    kind,
                    data: Some(ExpectedData::Bool(b)),
                }),
                None => Err("a boolean's `value` must be true or false".to_string()),
            };
        }
        if kind == Kind::Polygon {
            let vertices = vertices(&raw.fields["vertices"], false)?;
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(ExpectedData::Polygon {
                    vertices: vertices.into_iter().flatten().collect(),
                    area: number("area", &raw.fields["area"])?,
                    signed_area: number("signed_area", &raw.fields["signed_area"])?,
                }),
            });
        }
        if kind == Kind::PolyLine {
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(ExpectedData::PolyLine {
                    vertices: vertices(&raw.fields["vertices"], true)?,
                    length: number("length", &raw.fields["length"])?,
                }),
            });
        }
        if kind == Kind::Locus {
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(ExpectedData::Locus(locus_points(&raw.fields["points"])?)),
            });
        }
        if kind == Kind::PenStroke {
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(ExpectedData::Stroke(stroke_points(&raw.fields["points"])?)),
            });
        }
        if kind == Kind::List {
            let elements = raw.fields["elements"]
                .as_array()
                .ok_or("a list's `elements` must be an array")?
                .iter()
                .map(|e| Expected::deserialize(e).map_err(|err| format!("list element: {err}")))
                .collect::<Result<Vec<_>, _>>()?;
            // list replay compares a curve element by its bounds only, and the
            // harness samples no curve inside a list
            if elements.iter().any(|e| {
                matches!(&e.data, Some(ExpectedData::Curve { samples, .. }) if !samples.is_empty())
            }) {
                return Err("a curve inside a list carries no samples_curve".into());
            }
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(ExpectedData::List(elements)),
            });
        }
        if kind == Kind::PieChart {
            let center: [f64; 2] =
                serde_json::from_value(raw.fields["center"].clone()).map_err(|e| e.to_string())?;
            let radius = number("radius", &raw.fields["radius"])?;
            let fractions = raw.fields["fractions"]
                .as_array()
                .ok_or("a pie chart's `fractions` must be an array")?
                .iter()
                .map(sample_value)
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Expected {
                legacy_angle_number: false,
                kind,
                data: Some(ExpectedData::Pie {
                    center: (center[0], center[1]),
                    radius,
                    fractions,
                }),
            });
        }
        let mut nums = BTreeMap::new();
        for (name, v) in &raw.fields {
            let value = if kind == Kind::Line {
                line_coefficient(name, v)?
            } else {
                number(name, v)?
            };
            nums.insert(name.as_str(), value);
        }
        let f = |n: &str| nums[n];
        let curve_samples = || -> Result<Vec<CurveSample>, String> {
            raw.samples_curve
                .iter()
                .flatten()
                .map(|(t, v)| curve_sample(*t, v))
                .collect()
        };
        let data = match kind {
            Kind::Point => ExpectedData::Point {
                x: f("x"),
                y: f("y"),
            },
            Kind::Line => ExpectedData::Line {
                a: f("a"),
                b: f("b"),
                c: f("c"),
            },
            Kind::Segment => ExpectedData::Segment {
                x1: f("x1"),
                y1: f("y1"),
                x2: f("x2"),
                y2: f("y2"),
            },
            Kind::Circle => ExpectedData::Circle {
                cx: f("cx"),
                cy: f("cy"),
                r: f("r"),
            },
            Kind::Number | Kind::Angle => ExpectedData::Number(f("value")),
            Kind::Image => ExpectedData::Image,
            Kind::Button => ExpectedData::Button,
            Kind::Curve => {
                let samples = curve_samples()?;
                check_curve_parameters(f("start"), f("end"), &samples)?;
                ExpectedData::Curve {
                    start: f("start"),
                    end: f("end"),
                    samples,
                }
            }
            Kind::Vector => ExpectedData::Vector {
                x: f("x"),
                y: f("y"),
            },
            Kind::Ray => ExpectedData::Ray {
                x: f("x"),
                y: f("y"),
                a: f("a"),
                b: f("b"),
                c: f("c"),
            },
            Kind::Boolean => unreachable!("handled above"),
            // `Kind` is non-exhaustive: a kind without a golden type yet.
            other => return Err(format!("no golden data format for {other:?}")),
        };
        Ok(Expected {
            legacy_angle_number: false,
            kind,
            data: Some(data),
        })
    }
}

/// The scripting commands a script line may run without assigning a label
/// (the harness's `SCRIPTING` pattern).
const SCRIPTING_COMMANDS: &[&str] = &[
    "SetConstructionStep(",
    "ZoomIn(",
    "ZoomOut(",
    "SetActiveView(",
    "$imageAsset(",
];

/// How many lines of the script run a scripting command of their own.
fn scripting_lines(script: &[String]) -> usize {
    script
        .iter()
        .filter(|l| SCRIPTING_COMMANDS.iter().any(|c| l.starts_with(c)))
        .count()
}

/// Labels created by a script: the text before the first `=` of each line,
/// without the argument of a function.
pub fn script_labels(script: &[String]) -> BTreeSet<String> {
    script
        .iter()
        .filter_map(|l| {
            let line = l.split('#').next()?;
            // the label stands before the `:` of an equation line
            // (`a: 2x + 3y = 6`, whose `=` belongs to the equation) or the
            // `=` of any other line
            let sep = match (line.find(':'), line.find('=')) {
                (Some(c), Some(e)) if c < e => c,
                (_, Some(e)) => e,
                (Some(c), None) => c,
                (None, None) => return None,
            };
            Some(line_label(&line[..sep]))
        })
        .collect()
}

/// The label of a script line's left-hand side, such as `f` for `f(x)`.
pub fn line_label(lhs: &str) -> String {
    let lhs = lhs.trim();
    lhs.split_once('(')
        .filter(|(label, args)| {
            !label.is_empty()
                && args.strip_suffix(')').is_some_and(|args| {
                    args.split(',').all(|arg| {
                        let mut chars = arg.trim().chars();
                        chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
                            && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '\'')
                    })
                })
        })
        .map_or(lhs, |(label, _)| label)
        .trim_end()
        .to_string()
}

fn encoding(schema: u32) -> Result<Encoding, String> {
    match schema {
        1..=5 => Ok(Encoding {
            angles_as_numbers: schema == 1,
            signed_samples: schema >= 4,
            infinite_lines: schema >= 5,
        }),
        _ => Err(format!("unsupported schema {schema}")),
    }
}

/// Parses one snapshot object from JSON, in the format of `golden/SCHEMA.md`
/// (the `object` field of a verified t-pair output). The pairs were recorded
/// in the schema 2 encoding: angles carry the angle type, an infinite number
/// is written as undefined and a sample that is not finite as `null`.
pub fn expected_from_json(v: &serde_json::Value) -> Result<Expected, String> {
    let raw: RawObject = serde_json::from_value(v.clone()).map_err(|e| format!("object: {e}"))?;
    let mut expected = Expected::try_from(raw)?;
    expected.set_encoding(encoding(2)?)?;
    Ok(expected)
}

/// [`expected_from_json`] for a snapshot recorded in the encoding of
/// `schema`, such as one of a real file, whose samples keep their infinities.
pub fn expected_from_json_in(v: &serde_json::Value, schema: u32) -> Result<Expected, String> {
    let raw: RawObject = serde_json::from_value(v.clone()).map_err(|e| format!("object: {e}"))?;
    let mut expected = Expected::try_from(raw)?;
    expected.set_encoding(encoding(schema)?)?;
    Ok(expected)
}

/// Apply the file's angle encoding to a snapshot read outside a replay case,
/// such as a snapshot paired with an exported construction.
pub fn set_snapshot_schema(
    schema: u32,
    snapshot: &mut BTreeMap<String, Expected>,
) -> Result<(), String> {
    let encoding = encoding(schema)?;
    for (label, expected) in snapshot.iter_mut() {
        expected
            .set_encoding(encoding)
            .map_err(|e| format!("`{label}`: {e}"))?;
    }
    Ok(())
}

/// Parses and validates one file. `source` is only used in messages.
pub fn parse_file(text: &str, source: &str) -> Result<File, String> {
    let mut file: File =
        serde_json::from_str(text).map_err(|e| format!("{source}: malformed JSON: {e}"))?;
    encoding(file.schema).map_err(|e| format!("{source}: {e}"))?;
    for case in &mut file.cases {
        case.generator = file.generator.clone();
        case.schema = file.schema;
        for snapshot in &mut case.snapshots {
            set_snapshot_schema(file.schema, snapshot).map_err(|e| format!("{source}: {e}"))?;
        }
        validate_case(case).map_err(|e| format!("{source}: case `{}`: {e}", case.id))?;
    }
    Ok(file)
}

/// The earlier snapshot whose full set of labels an undo restores.
/// A script can allocate new labels when run again.
fn restored_snapshot(steps: &[Step], i: usize, scripted: bool) -> Option<usize> {
    let previous = i.checked_sub(2)?;
    match (&steps[i - 1], &steps[i]) {
        (Step::Undo, Step::Redo) | (Step::Redo, Step::Undo) if !scripted => Some(previous),
        (Step::Redefine { .. }, Step::Undo) => Some(previous),
        (Step::Delete { .. } | Step::Undo, Step::Undo) => {
            let count = steps[..=i]
                .iter()
                .rev()
                .take_while(|s| **s == Step::Undo)
                .count();
            let before = i.checked_sub(2 * count)?;
            steps[before + 1..=before + count]
                .iter()
                .all(|s| matches!(s, Step::Delete { .. }))
                .then_some(before)
        }
        _ => None,
    }
}

/// Reading a four-output Tangent seeds the contact points from the saved
/// lines. A pole can move back onto an arc, or two contacts can split at
/// touching circles. A formerly hidden slot then gets a default line name.
/// No earlier label can disappear, even on a scripted step.
fn restored_contacts(case: &Case, previous: usize, i: usize) -> bool {
    let before = &case.snapshots[previous];
    let after = &case.snapshots[i];
    if before.len() >= after.len() || !before.keys().all(|key| after.contains_key(key)) {
        return false;
    }
    let added = after.len() - before.len();
    let line_names = "fghijklmnpqrstabcde";
    let mut defaults = line_names
        .chars()
        .map(|name| name.to_string())
        .filter(|name| !before.contains_key(name));
    for _ in 0..added {
        if !defaults.next().is_some_and(|name| {
            after
                .get(&name)
                .is_some_and(|obj| obj.kind == Kind::Line && obj.data.is_some())
        }) {
            return false;
        }
    }
    let commands = case.steps[..=previous]
        .iter()
        .filter_map(|step| match step {
            Step::Run {
                line,
                reported: false,
                ..
            }
            | Step::Add { line } => Some(line),
            _ => None,
        });
    case.script.iter().chain(commands).any(|line| {
        let Some((label, "Tangent", args)) = command_args(line) else {
            return false;
        };
        if args.len() != 2
            || !args.iter().all(|arg| {
                before.get(*arg).is_some_and(|obj| {
                    matches!(
                        obj.kind,
                        Kind::Circle | Kind::Conic | Kind::Sector | Kind::Arc
                    )
                })
            })
        {
            return false;
        }
        let named = before
            .iter()
            .filter(|(name, obj)| {
                obj.kind == Kind::Line && (*name == label || indexed_prefix(name) == Some(label))
            })
            .count();
        // Default names from an earlier read already occupy slots.
        let earlier = before
            .iter()
            .filter(|(name, obj)| {
                obj.kind == Kind::Line
                    && name.len() == 1
                    && line_names.contains(name.as_str())
                    && *name != label
                    && !case.snapshots[0].contains_key(*name)
                    && !case.steps[..=previous].iter().any(|step| {
                        let line = match step {
                            Step::Run { line, .. } | Step::Add { line } => line,
                            _ => return false,
                        };
                        line.split_once('=')
                            .is_some_and(|(lhs, _)| lhs.trim() == *name)
                    })
            })
            .count();
        named > 0 && named + earlier + added <= 4
    })
}

fn validate_case(case: &Case) -> Result<(), String> {
    if case.id.is_empty() {
        return Err("empty id".into());
    }
    if case.group == "cascell" && case.cascell.is_none()
        || case.cascell.as_ref().is_some_and(|row| {
            !matches!(case.group.as_str(), "cas" | "cascell")
                || row.input.trim().is_empty()
                || case.steps.len() != 1
        })
    {
        return Err("a cascell case needs one input and only the initial step".into());
    }
    if (case.group == "spreadsheet") != case.spreadsheet.is_some() {
        return Err("only spreadsheet cases can record spreadsheet actions".into());
    }
    if let Some(actions) = &case.spreadsheet {
        if actions.is_empty() || case.steps.len() != 1 {
            return Err("a spreadsheet case needs actions and only the initial step".into());
        }
        let valid_address = |label: &str| {
            geo_kernel::spreadsheet::Address::parse(label).is_some_and(|a| a.label() == label)
        };
        let mut observed = BTreeSet::new();
        let mut observed_visibility = BTreeSet::new();
        let mut observed_flags = false;
        let mut observed_order = false;
        let mut analysis_size = None;
        for (index, step) in actions.iter().enumerate() {
            let cell = step.cell.as_deref().is_some_and(valid_address);
            let valid = match step.action {
                SpreadsheetAction::Edit => {
                    cell && step.input.is_some() && step.observe.is_none() && step.target.is_none()
                }
                SpreadsheetAction::Visibility | SpreadsheetAction::Show => {
                    observed_visibility.extend(step.cell.as_deref());
                    cell && step.input.is_none() && step.observe.is_none() && step.target.is_none()
                }
                SpreadsheetAction::Command => {
                    step.cell.is_none()
                        && step.target.is_none()
                        && step.observe.is_some()
                        && step
                            .input
                            .as_ref()
                            .is_some_and(|input| !input.trim().is_empty())
                }
                SpreadsheetAction::Load => {
                    step.cell.is_none()
                        && step.target.is_none()
                        && step.observe.is_none()
                        && step.input.as_ref().is_some_and(|xml| !xml.is_empty())
                }
                SpreadsheetAction::Drag => {
                    cell && step.target.as_deref().is_some_and(valid_address)
                        && step.input.is_none()
                        && step.observe.is_none()
                        && step.cell != step.target
                }
                SpreadsheetAction::AnalyzeOneVariable => {
                    use geo_app_core::spreadsheet::{Analysis, Selection};
                    use geo_kernel::spreadsheet::Address;
                    let selection = step.cell.as_deref().filter(|_| cell).and_then(|anchor| {
                        let end = step
                            .target
                            .as_deref()
                            .filter(|target| valid_address(target))?;
                        Some(Selection::cells(
                            Address::parse(anchor)?,
                            Address::parse(end)?,
                        ))
                    });
                    analysis_size = selection.and_then(|selection| {
                        Analysis::new(selection)
                            .ok()
                            .map(|analysis| analysis.cell_count())
                    });
                    analysis_size.is_some() && step.input.is_none() && step.observe.is_none()
                }
                action if crate::sheet::is_trace_action(action) => {
                    step.cell.is_none() && step.observe.is_none() && step.sheet.traces.is_some()
                }
                action if crate::sheet::is_sheet_action(action) => {
                    (cell || (step.action == SpreadsheetAction::Import && step.cell.is_none()))
                        && step.observe.is_none()
                        && step.target.as_deref().is_none_or(valid_address)
                        && step.sheet.recorded()
                }
                SpreadsheetAction::DegreeMode | SpreadsheetAction::EqualsRequired => {
                    index == 0
                        && step.cell.is_none()
                        && step.input.is_none()
                        && step.target.is_none()
                        && step.observe.is_none()
                }
                SpreadsheetAction::Undo
                | SpreadsheetAction::Redo
                | SpreadsheetAction::Reload
                | SpreadsheetAction::ObserveFlags
                | SpreadsheetAction::ObserveOrder => {
                    observed_flags |= step.action == SpreadsheetAction::ObserveFlags;
                    observed_order |= step.action == SpreadsheetAction::ObserveOrder;
                    step.cell.is_none()
                        && step.target.is_none()
                        && step.input.is_none()
                        && step.observe.is_none()
                }
                _ => false,
            };
            observed.extend(step.sheet.labels.iter().flatten());
            if let Some(labels) = &step.observe {
                observed.extend(labels.iter());
            }
            if matches!(
                step.action,
                SpreadsheetAction::Load | SpreadsheetAction::Reload
            ) {
                analysis_size = None;
            }
            let valid_analysis = match (analysis_size, &step.analysis) {
                (None, None) => true,
                (Some(size), Some(summary)) => {
                    use geo_app_core::spreadsheet::STATISTICS;
                    summary.group_type == "RAWDATA"
                        && summary.values.len() == size
                        && summary.values.iter().all(|value| value.is_finite())
                        && summary.rows.len() == STATISTICS.len()
                        && summary.rows.iter().zip(STATISTICS).all(|(row, (id, _))| {
                            row.id == id && !row.command.is_empty() && row.raw_value().is_some()
                        })
                }
                _ => false,
            };
            if !valid
                || !valid_analysis
                || (step.action == SpreadsheetAction::Load) != step.view.is_some()
                || !step.cells.keys().all(|label| valid_address(label))
                || step.flags.is_some() != observed_flags
                || step.order.is_some() != observed_order
                || !(step.sheet.recorded() || step.outputs.keys().eq(observed.iter().copied()))
                || !step
                    .visible
                    .iter()
                    .flat_map(|visible| visible.keys())
                    .eq(observed_visibility.iter().copied())
            {
                return Err("invalid spreadsheet step".into());
            }
        }
    }
    if (case.group == "casview") != case.casview.is_some() {
        return Err("only casview cases can record CAS view actions".into());
    }
    if let Some(actions) = &case.casview {
        if actions.is_empty() || case.steps.len() != 1 {
            return Err(
                "a casview case needs actions and only the initial construction step".into(),
            );
        }
        let mut count = 0;
        for step in actions {
            let has_input = step
                .input
                .as_ref()
                .is_some_and(|input| !input.trim().is_empty());
            let valid = match step.action {
                CasAction::Evaluate => {
                    has_input && step.row == count + 1 && step.rows.len() == count + 1
                }
                CasAction::Edit | CasAction::StaticEdit => {
                    has_input && step.row <= count && step.rows.len() == count
                }
                CasAction::Delete => {
                    step.input.is_none() && step.row <= count && step.rows.len() < count
                }
                CasAction::Undo | CasAction::Redo => step.input.is_none(),
                CasAction::Enter => {
                    step.input.is_none() && step.row == count + 1 && step.rows.len() == count + 1
                }
                CasAction::Load => {
                    step.xml.is_some() && (1..=2000).contains(&step.repeat.unwrap_or(1))
                }
                CasAction::Visibility => {
                    step.visible.is_some() && step.view_xml.is_some() && step.rows.len() == count
                }
            };
            if !valid || step.row == 0 {
                return Err(format!(
                    "invalid CAS view action {:?} for row {}",
                    step.action, step.row
                ));
            }
            count = step.rows.len();
        }
    }
    if let Some(view) = case.view {
        let [xmin, xmax, ymin, ymax, xscale, yscale] = view;
        if !view.iter().all(|v| v.is_finite())
            || xmin > xmax
            || ymin >= ymax
            || xscale <= 0.0
            || yscale <= 0.0
        {
            return Err("invalid sampling view".into());
        }
    }
    if case.steps.first() != Some(&Step::Initial) {
        return Err("the first step must be `initial`".into());
    }
    if case.steps.iter().skip(1).any(|s| *s == Step::Initial) {
        return Err("`initial` may only be the first step".into());
    }
    if case.steps.len() != case.snapshots.len() {
        return Err(format!(
            "{} steps but {} snapshots",
            case.steps.len(),
            case.snapshots.len()
        ));
    }
    // A scripting command assigns nothing (`SetConstructionStep(3)`, as
    // the harness's SCRIPTING lines); every other line must.
    let labels = script_labels(&case.script);
    if labels.len() + scripting_lines(&case.script) != case.script.len() {
        return Err("script lines must each define a distinct `label = ...`".into());
    }
    let scripted = runs_scripts(&case.steps);
    let mut previous_keys: Option<BTreeSet<String>> = None;
    let mut boundary_prefixes = BTreeSet::new();
    let mut tangent_prefixes = BTreeSet::new();
    let mut has_point_list = false;
    let mut has_root_interval = false;
    for (i, snap) in case.snapshots.iter().enumerate() {
        let keys: BTreeSet<String> = snap.keys().cloned().collect();
        if let Some(observe) = &case.observe {
            if keys != *observe || keys.is_empty() {
                return Err(format!("snapshot {i} does not match its observed labels"));
            }
            continue;
        }
        if let Step::Append { line } = &case.steps[i] {
            let label = geo_kernel::script::assignment_label(line)
                .ok_or_else(|| format!("snapshot {i} append must assign a label"))?;
            let previous = previous_keys.as_ref().expect("first step is initial");
            if !previous.is_subset(&keys)
                || keys
                    .difference(previous)
                    .any(|key| key != label && indexed_prefix(key) != Some(label_prefix(label)))
            {
                return Err(format!("snapshot {i} has invalid labels after append"));
            }
            boundary_prefixes.insert(label_prefix(label));
            previous_keys = Some(keys);
            continue;
        }
        if let Some(previous) = restored_snapshot(&case.steps, i, scripted) {
            if !case.snapshots[previous].keys().eq(snap.keys())
                && !restored_contacts(case, previous, i)
            {
                return Err(format!(
                    "snapshot {i} does not restore the labels of snapshot {previous}"
                ));
            }
            previous_keys = Some(keys);
            continue;
        }
        match &previous_keys {
            None => {
                // The sides and new vertices of a polygon get labels of
                // their own (see `golden/SCHEMA.md`).
                let names = PolygonNames::of(&case.script, |label| {
                    snap.get(label).map(|object| object.kind)
                });
                let directrices = directrix_labels(&case.script);
                let mut outputs = labels.clone();
                // When tracking all live labels the desktop with Giac
                // also reports the free number made by AlgoIntegral.
                // Two antiderivatives of the same source can share it.
                let mut antiderivatives = BTreeSet::new();
                let mut clip_prefixes = BTreeSet::new();
                let mut rotated_prefixes = BTreeSet::new();
                for line in &case.script {
                    outputs.extend(referenced_axes(line).map(str::to_owned));
                    if let Some((label, "Integral" | "IntegralBetween", args)) = command_args(line)
                    {
                        if let [source] = args.as_slice() {
                            if snap.get(label).is_some_and(|o| o.kind == Kind::Function) {
                                antiderivatives.insert(*source);
                            }
                        }
                    }
                    if let Some((_, rhs)) = line.split('#').next().and_then(|s| s.split_once('=')) {
                        for name in rhs.split(|ch: char| !ch.is_alphanumeric() && ch != '_') {
                            if matches!(name, "xAxis" | "yAxis") {
                                outputs.insert(name.to_string());
                            }
                        }
                    }
                    if let Some((
                        label,
                        "Difference" | "IntersectPath" | "IntersectRegion" | "IntersectionPaths",
                        _,
                    )) = command_args(line)
                    {
                        clip_prefixes.insert(label_prefix(label));
                    }
                    // `Union(polygon, polygon)` clips; two lists make a list.
                    if let Some(label) =
                        polygon_union(line, |arg| snap.get(arg).map(|object| object.kind))
                    {
                        clip_prefixes.insert(label_prefix(label));
                    }
                    if let Some((label, kind)) = implicit_output(line, snap) {
                        let prefix = label_prefix(label);
                        if kind == Kind::Line {
                            tangent_prefixes.insert(prefix);
                        } else {
                            boundary_prefixes.insert(prefix);
                        }
                        if !keys.contains(label)
                            && !keys.iter().any(|key| indexed_prefix(key) == Some(prefix))
                        {
                            outputs.remove(label);
                        }
                    }
                    if let Some((label, "Intersect", args)) = command_args(line) {
                        let kind = |name: &str| snap.get(name).map(|o| o.kind);
                        match args.as_slice() {
                            [a, b] => {
                                let boundary =
                                    |k| matches!(k, Some(Kind::Polygon | Kind::PolyLine));
                                let carrier =
                                    |k| matches!(k, Some(Kind::Line | Kind::Segment | Kind::Ray));
                                let (a, b) = (kind(a), kind(b));
                                if boundary(a) && (boundary(b) || carrier(b))
                                    || boundary(b) && carrier(a)
                                    || a == Some(Kind::Curve) && carrier(b)
                                    || b == Some(Kind::Curve) && carrier(a)
                                    || (a, b) == (Some(Kind::Curve), Some(Kind::Curve))
                                {
                                    boundary_prefixes.insert(label_prefix(label));
                                }
                            }
                            [a, b, _, _] => {
                                has_root_interval |= (kind(a), kind(b))
                                    == (Some(Kind::Function), Some(Kind::Function));
                            }
                            _ => {}
                        }
                    }
                    if let Some((label, "Vertex" | "Corner", args)) = command_args(line) {
                        if matches!(args.as_slice(), [arg] if arg.contains(['<', '>'])
                            || snap.get(*arg).is_some_and(|o| o.kind == Kind::FunctionNVar))
                        {
                            boundary_prefixes.insert(label_prefix(label));
                        }
                    }
                    if let Some((_, "Point", args)) = command_args(line) {
                        has_point_list |= matches!(args.as_slice(), [arg]
                            if arg.starts_with('{')
                                || snap.get(*arg).is_some_and(|o| o.kind == Kind::List));
                    }
                    if let Some((label, "Angle", args)) = command_args(line) {
                        match args.as_slice() {
                            [arg] if snap.get(*arg).is_some_and(|o| o.kind == Kind::Angle) => {
                                outputs.remove(label);
                            }
                            [from, center, by]
                                if [from, center].iter().all(|&&p| {
                                    snap.get(p).is_some_and(|o| o.kind == Kind::Point)
                                }) && snap.get(*by).is_none_or(|o| o.kind.is_number()) =>
                            {
                                rotated_prefixes.insert(format!("{from}'"));
                            }
                            _ => {}
                        }
                    }
                    if let Some((label, "Segment", args)) = command_args(line) {
                        if let [a, b, polygon] = args.as_slice() {
                            if [a, b]
                                .iter()
                                .all(|&&p| snap.get(p).is_some_and(|o| o.kind == Kind::Point))
                                && snap.get(*polygon).is_some_and(|o| o.kind == Kind::Polygon)
                            {
                                outputs.remove(label);
                            }
                        }
                    }
                }
                // Only accept the next available index, up to the
                // number of distinct integral sources. Replay checks
                // each constant's presence, value and subsequent edits.
                let mut next = 1;
                for _ in antiderivatives {
                    while outputs.contains(&format!("c_{{{next}}}"))
                        || outputs.contains(&format!("c_{next}"))
                    {
                        next += 1;
                    }
                    let name = format!("c_{{{next}}}");
                    if !snap.get(&name).is_some_and(|o| o.kind == Kind::Number) {
                        break;
                    }
                    outputs.insert(name);
                    next += 1;
                }
                let created = |key: &str| {
                    if indexed_prefix(key).is_some_and(|p| clip_prefixes.contains(p))
                        && matches!(snap[key].kind, Kind::Segment | Kind::Polygon)
                    {
                        return true;
                    }
                    match snap[key].kind {
                        Kind::Point => {
                            names.point(key)
                                || rotated_prefixes.contains(label_prefix(key))
                                || has_point_list && POINT_LABELS.contains(&label_prefix(key))
                        }
                        Kind::Segment => names.segment(key),
                        // `Directrix` gives both lines the script label, so the
                        // second one gets an index of it.
                        Kind::Line => indexed_prefix(key).is_some_and(|p| directrices.contains(p)),
                        _ => false,
                    }
                };
                check_keys(&keys, &outputs, created).map_err(|e| format!("snapshot {i}: {e}"))?;
                previous_keys = Some(keys);
            }
            Some(previous) if matches!(&case.steps[i], Step::Add { .. }) => {
                let Step::Add { line } = &case.steps[i] else {
                    unreachable!()
                };
                let mut labels = script_labels(std::slice::from_ref(line));
                if labels.len() != 1 || !labels.is_disjoint(previous) || !previous.is_subset(&keys)
                {
                    return Err(format!(
                        "snapshot {i} has invalid labels after adding a command"
                    ));
                }
                labels.extend(
                    referenced_axes(line)
                        .filter(|&axis| !previous.contains(axis))
                        .map(str::to_owned),
                );
                let added = keys.difference(previous).cloned().collect();
                // the image of a polygon brings its sides (`Transform.transformPoly`)
                let sides = transformed_arg(line).is_some();
                check_keys(&added, &labels, |key| sides && key.ends_with('\''))
                    .map_err(|e| format!("snapshot {i}: {e}"))?;
                previous_keys = Some(keys);
            }
            Some(_)
                if case.steps[i] == Step::Undo
                    && i >= 2
                    && matches!(case.steps[i - 1], Step::Add { .. }) =>
            {
                if !case.snapshots[i - 2].keys().eq(snap.keys()) {
                    return Err(format!("snapshot {i} does not undo the preceding addition"));
                }
                previous_keys = Some(keys);
            }
            // The harness can track every live label, including an object
            // brought back by undo after a deletion. Every restored label
            // must match the complete set from the earlier snapshot.
            Some(_)
                if i >= 2
                    && matches!(
                        (&case.steps[i - 1], &case.steps[i]),
                        (Step::Delete { .. } | Step::Redo, Step::Undo) | (Step::Undo, Step::Redo)
                    )
                    && case.snapshots[i - 2].keys().eq(snap.keys()) =>
            {
                previous_keys = Some(keys);
            }
            // A script makes, deletes and renames objects as it likes, and a
            // polygon with a new definition loses its sides.
            Some(_)
                if matches!(
                    &case.steps[i],
                    Step::Click { .. }
                        | Step::DragEnd { .. }
                        | Step::EditorKey { .. }
                        | Step::EditorSubmit { .. }
                        | Step::Run { .. }
                        | Step::Redefine { .. }
                        | Step::Animate { .. }
                        | Step::Undo
                        | Step::Redo
                        | Step::Reload
                        | Step::ReloadGgb
                        | Step::Move { .. }
                        | Step::SetNumber { .. }
                        | Step::OutlyingIntersections { .. }
                ) && runs_scripts(&case.steps) =>
            {
                previous_keys = Some(keys);
            }
            Some(previous)
                if matches!(&case.steps[i], Step::Redefine { line }
                    if replaced_tangent(&case.script, line, previous, &keys)) =>
            {
                previous_keys = Some(keys);
            }
            Some(previous) if matches!(&case.steps[i], Step::Delete { .. }) => {
                let Step::Delete { label } = &case.steps[i] else {
                    unreachable!()
                };
                // Older recordings omit arbitrary constants.
                let unrecorded = is_arbitrary_constant_label(label);
                if !(previous.contains(label) || unrecorded)
                    || keys.contains(label)
                    || !keys.is_subset(previous)
                {
                    return Err(format!("snapshot {i} has invalid labels after deletion"));
                }
                previous_keys = Some(keys);
            }
            Some(_)
                if i > 0
                    && matches!(case.steps[i], Step::ReloadGgb | Step::Reload)
                    && restored_contacts(case, i - 1, i) =>
            {
                previous_keys = Some(keys);
            }
            Some(previous) if *previous != keys => {
                // These algorithms retain their earlier outputs and can
                // publish new point labels on a move.
                if !previous.is_subset(&keys)
                    || keys.difference(previous).any(|key| match snap[key].kind {
                        Kind::Point => {
                            !(indexed_prefix(key).is_some_and(|p| boundary_prefixes.contains(p))
                                || (has_point_list || has_root_interval)
                                    && POINT_LABELS.contains(&label_prefix(key)))
                        }
                        Kind::Line => {
                            !indexed_prefix(key).is_some_and(|p| tangent_prefixes.contains(p))
                        }
                        _ => true,
                    })
                {
                    return Err(format!("snapshot {i} labels differ from snapshot 0"));
                }
                previous_keys = Some(keys);
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Replacing one tangent by a line deletes the other output of the
/// command together with the objects that read that output.
fn replaced_tangent(
    script: &[String],
    line: &str,
    before: &BTreeSet<String>,
    after: &BTreeSet<String>,
) -> bool {
    let Some(lhs) = geo_kernel::script::assignment_label(line) else {
        return false;
    };
    let Some((prefix, n)) = lhs.split_once('_') else {
        return false;
    };
    let (kept, removed) = match n {
        "1" | "{1}" => (1, 2),
        "2" | "{2}" => (2, 1),
        _ => return false,
    };
    let sibling = format!("{prefix}_{{{removed}}}");
    if !after.contains(&format!("{prefix}_{{{kept}}}"))
        || !before.contains(&sibling)
        || !script.iter().any(
            |source| matches!(command_args(source), Some((label, "Tangent", _)) if label == prefix),
        )
    {
        return false;
    }
    let short = format!("{prefix}_{removed}");
    let mut expected = before.clone();
    expected.remove(&sibling);
    let mut lost = BTreeSet::from([short.as_str(), sibling.as_str()]);
    for source in script {
        if let Some((label, rhs)) = source.split_once('=') {
            // Search nested expressions too, respecting quoted strings,
            // comments and variables bound by a command.
            let without_lost =
                geo_kernel::bound::rename_words(rhs, &|name| lost.contains(name).then_some(""));
            if without_lost != rhs {
                expected.remove(label.trim());
                lost.insert(label.trim());
            }
        }
    }
    *after == expected
}

/// The part of a label before its first `_`, which GeoGebra numbers when a
/// command creates several objects (`t` -> `t_{1}`, `t_{2}`).
pub(crate) fn label_prefix(label: &str) -> &str {
    label.split('_').next().unwrap_or(label)
}

/// `Some(prefix)` when `key` has the form `prefix_{n}` with `n` a positive
/// integer written without leading zeros.
pub(crate) fn indexed_prefix(key: &str) -> Option<&str> {
    let (prefix, rest) = key.split_once("_{")?;
    let n = rest.strip_suffix('}')?;
    let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    (digits && !n.starts_with('0') && !prefix.is_empty() && !prefix.contains('_')).then_some(prefix)
}

/// `LabelType.pointLabels`: the default labels of new points.
const POINT_LABELS: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "Z",
];

/// `LabelType.lineLabels`: the default labels of new segments.
const LINE_LABELS: &[&str] = &[
    "f", "g", "h", "i", "j", "k", "l", "m", "n", "p", "q", "r", "s", "t", "a", "b", "c", "d", "e",
];

/// The labels the `Polygon(...)` lines of a script can give to the objects
/// they create on their own:
///
/// - `Polygon(A, B, n)` with `n` a number (a literal, or a label recorded
///   as a number): new vertices from the default point labels and sides
///   from the default segment labels, each optionally indexed;
/// - any other `Polygon(...)`: sides named after a vertex, the vertex label
///   in lower case, indexed when it is one character, else the default
///   segment labels.
#[derive(Default)]
struct PolygonNames {
    points: BTreeSet<String>,
    segments: BTreeSet<String>,
    /// Bases that also take `_<digits>` or `_{<digits>}`.
    indexed_points: BTreeSet<String>,
    indexed_segments: BTreeSet<String>,
}

impl PolygonNames {
    fn of(script: &[String], kind: impl Fn(&str) -> Option<Kind>) -> PolygonNames {
        let mut names = PolygonNames::default();
        // A fixed-vertex polygon image is made from the labelled images of
        // its points. Track possible labels through every step in the chain.
        // None represents an indexed label, whose image takes a default label.
        let mut polygons: BTreeMap<&str, BTreeSet<Option<String>>> = BTreeMap::new();
        for line in script {
            let Some((label, command, args)) = command_args(line) else {
                continue;
            };
            if command == "Polygon"
                && args.len() >= 3
                && args
                    .iter()
                    .all(|arg| kind(arg) == Some(Kind::Point) || names.point(arg))
            {
                polygons.insert(label, args.iter().map(|v| Some(v.to_string())).collect());
                continue;
            }
            let Some(vertices) = transformed_arg(line).and_then(|src| polygons.get(src)) else {
                continue;
            };
            let mut image = BTreeSet::new();
            for vertex in vertices {
                if let Some(vertex) = vertex
                    .as_ref()
                    .filter(|v| !v.contains('_') && !v.ends_with("'''"))
                {
                    let prime = format!("{vertex}'");
                    if names.points.contains(&prime) || kind(&prime) == Some(Kind::Point) {
                        names.indexed_points.insert(prime.clone());
                        names.indexed_segments.insert(prime.to_lowercase());
                        image.insert(None);
                    }
                    names.points.insert(prime.clone());
                    names.segments.insert(prime.to_lowercase());
                    image.insert(Some(prime));
                } else {
                    names.default_points();
                    for base in POINT_LABELS {
                        names.indexed_segments.insert(base.to_lowercase());
                        image.insert(Some(base.to_string()));
                    }
                    image.insert(None);
                }
            }
            names.default_segments();
            polygons.insert(label, image);
        }
        for line in script {
            let Some((_, command, args)) = command_args(line) else {
                continue;
            };
            let number = |arg: &str| match kind(arg) {
                Some(k) => k.is_number(),
                None => arg.parse::<f64>().is_ok(),
            };
            let point = |arg: &str| kind(arg) == Some(Kind::Point);
            if command == "Difference"
                || matches!(
                    command,
                    "IntersectPath" | "IntersectRegion" | "IntersectionPaths"
                ) && args
                    .iter()
                    .filter(|&&arg| kind(arg) == Some(Kind::Polygon))
                    .count()
                    == 2
                || polygon_union(line, |arg| kind(arg)).is_some()
            {
                names.default_points();
                names.default_segments();
                continue;
            }
            if command == "Angle"
                && args.len() == 3
                && point(args[0])
                && point(args[1])
                && kind(args[2]).is_none_or(Kind::is_number)
                && (args[0].contains('_') || args[0].ends_with("'''"))
            {
                names.default_points();
            }
            if command == "Segment" {
                if args.len() == 2 && point(args[0]) && number(args[1]) {
                    names.default_points();
                }
                continue;
            }
            if command == "Polygon"
                && args.len() == 3
                && point(args[0])
                && point(args[1])
                && number(args[2])
            {
                names.default_points();
                names.default_segments();
                continue;
            }
            if !matches!(command, "Polygon" | "RigidPolygon") {
                continue;
            }
            if args.len() < 2 {
                continue;
            }
            for vertex in &args {
                let lower = vertex.to_lowercase();
                if lower == "\u{647}" {
                    names.indexed_segments.insert("\u{647}\u{640}".into());
                } else if lower.encode_utf16().count() == 1 {
                    names.indexed_segments.insert(lower);
                } else {
                    names.segments.insert(lower);
                    names.default_segments();
                }
            }
        }
        names
    }

    fn default_points(&mut self) {
        self.indexed_points
            .extend(POINT_LABELS.iter().map(|l| l.to_string()));
    }

    fn default_segments(&mut self) {
        self.indexed_segments
            .extend(LINE_LABELS.iter().map(|l| l.to_string()));
    }

    fn point(&self, key: &str) -> bool {
        self.points.contains(key) || matches_indexed(key, &self.indexed_points)
    }

    fn segment(&self, key: &str) -> bool {
        self.segments.contains(key) || matches_indexed(key, &self.indexed_segments)
    }
}

/// Whether `key` is one of `bases`, or one of them followed by `_<n>` or
/// `_{<n>}` with `n` a positive integer without leading zeros.
fn matches_indexed(key: &str, bases: &BTreeSet<String>) -> bool {
    if bases.contains(key) {
        return true;
    }
    let Some((base, index)) = key.split_once('_') else {
        return false;
    };
    let n = index
        .strip_prefix('{')
        .and_then(|i| i.strip_suffix('}'))
        .unwrap_or(index);
    let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0');
    digits && bases.contains(base)
}

fn referenced_axes(line: &str) -> impl Iterator<Item = &str> {
    line.split('#')
        .next()
        .and_then(|line| line.split_once('='))
        .into_iter()
        .flat_map(|(_, rhs)| rhs.split(|ch: char| !ch.is_alphanumeric() && ch != '_'))
        .filter(|name| matches!(*name, "xAxis" | "yAxis"))
}

/// The labels of the script lines `name = Directrix(...)`.
fn directrix_labels(script: &[String]) -> BTreeSet<&str> {
    script
        .iter()
        .filter_map(|line| {
            let (label, rhs) = line.split('#').next()?.split_once('=')?;
            rhs.trim().starts_with("Directrix(").then_some(label.trim())
        })
        .collect()
}

/// The label, command and arguments of a script line.
fn command_args(line: &str) -> Option<(&str, &str, Vec<&str>)> {
    let (label, rhs) = line.split('#').next()?.split_once('=')?;
    let (name, inner) = rhs.trim().split_once('(')?;
    let args = inner.strip_suffix(')')?.split(',').map(str::trim).collect();
    Some((label.trim(), name.trim(), args))
}

/// The label of `name = Union(polygon, polygon)` (`AlgoPolygonUnion`): a
/// polygon is a recorded polygon or one built inside the command. `None`
/// for the union of two lists, which makes one list.
fn polygon_union(line: &str, kind: impl Fn(&str) -> Option<Kind>) -> Option<&str> {
    let (label, command, _) = command_args(line)?;
    if command != "Union" {
        return None;
    }
    let (_, rhs) = line.split('#').next()?.split_once('=')?;
    let (_, args) = geo_kernel::script::split_call(rhs.trim())?;
    let polygon =
        |arg: &str| kind(arg) == Some(Kind::Polygon) || arg.trim_start().starts_with("Polygon(");
    (args.len() == 2 && args.iter().all(|arg| polygon(arg))).then_some(label)
}

pub(crate) fn implicit_output<'a>(
    line: &'a str,
    snapshot: &BTreeMap<String, Expected>,
) -> Option<(&'a str, Kind)> {
    let (label, command, args) = command_args(line)?;
    let [a, b] = args.as_slice() else { return None };
    let (a, b) = (snapshot.get(*a)?.kind, snapshot.get(*b)?.kind);
    if command == "Tangent" {
        return matches!(
            (a, b),
            (Kind::Point | Kind::Line, Kind::ImplicitCurve) | (Kind::ImplicitCurve, Kind::Point)
        )
        .then_some((label, Kind::Line));
    }
    if command != "Intersect" {
        return None;
    }
    let partner = |k| {
        matches!(
            k,
            Kind::Line
                | Kind::Segment
                | Kind::Ray
                | Kind::PolyLine
                | Kind::Function
                | Kind::Conic
                | Kind::Circle
                | Kind::Arc
                | Kind::Sector
                | Kind::ImplicitCurve
        )
    };
    (a == Kind::ImplicitCurve && partner(b) || b == Kind::ImplicitCurve && partner(a))
        .then_some((label, Kind::Point))
}

/// The transformed object of a script line `name = Mirror(p, ...)` and the
/// other transformations, when the line creates the sides of a polygon's
/// image as well (`Transform.transformPoly`).
fn transformed_arg(line: &str) -> Option<&str> {
    let (_, rhs) = line.split('#').next()?.split_once('=')?;
    let rhs = rhs.trim();
    let (func, rest) = rhs.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    if func == "ApplyMatrix" {
        return inner.rsplit(',').next().map(str::trim);
    }
    if !matches!(
        func,
        "Mirror" | "Reflect" | "Rotate" | "Dilate" | "Shear" | "Stretch" | "Translate"
    ) {
        return None;
    }
    inner.split(',').map(str::trim).next()
}

/// Snapshot keys must match the script labels: each label is either a key
/// itself, or (for a command with several outputs) is replaced by one or
/// more keys `<prefix>_{n}`. Any other key must be an object created by a
/// line on its own (`created`).
fn check_keys(
    keys: &BTreeSet<String>,
    labels: &BTreeSet<String>,
    created: impl Fn(&str) -> bool,
) -> Result<(), String> {
    let replaced: BTreeSet<&str> = labels
        .iter()
        .filter(|l| !keys.contains(*l))
        .map(|l| label_prefix(l))
        .collect();
    let mut used = BTreeSet::new();
    for key in keys.iter().filter(|k| !labels.contains(*k)) {
        match indexed_prefix(key) {
            Some(p) if replaced.contains(p) => {
                used.insert(p);
            }
            _ if created(key) => {}
            _ => return Err(format!("unexpected label `{key}`")),
        }
    }
    if let Some(l) = labels
        .iter()
        .find(|l| !keys.contains(*l) && !used.contains(label_prefix(l)))
    {
        return Err(format!("no label for script object `{l}`"));
    }
    Ok(())
}

/// Every golden file: all `*.json` under `<root>/golden/` plus the fixture.
pub fn collect_paths(root: &Path) -> Result<Vec<PathBuf>, String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
        let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                walk(&path, out)?;
            } else if path.extension().is_some_and(|e| e == "json") {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut paths = Vec::new();
    let golden = root.join("golden");
    if golden.is_dir() {
        walk(&golden, &mut paths)?;
    }
    paths.push(root.join("crates/geo-golden/tests/fixtures/format-sample.json"));
    paths.sort();
    Ok(paths)
}

/// In these topics the same commands give different answers in the
/// two installations of the pinned Desktop. Validate both recordings
/// even on machines that cannot load the native library.
fn recorded_file(root: &Path, path: &Path, text: &str, shown: &str) -> Result<File, String> {
    let file = parse_file(text, shown)?;
    let relative = match path.strip_prefix(root.join("golden/parsefunctions")) {
        Ok(p)
            if matches!(
                p.to_str(),
                Some(
                    "fractionalcas.json"
                        | "fractionalpart.json"
                        | "casreuse.json"
                        | "caslifetime.json"
                        | "casconstants.json"
                        | "casrename.json"
                        | "casbindings.json"
                )
            ) =>
        {
            p
        }
        _ => return Ok(file),
    };
    let other = root
        .join("crates/geo-golden/tests/fixtures/giac/parsefunctions")
        .join(relative);
    let native =
        std::fs::read_to_string(&other).map_err(|e| format!("{}: {e}", other.display()))?;
    let with_giac = parse_file(&native, &other.display().to_string())?;
    if recording_inputs(text)? != recording_inputs(&native)? {
        return Err(format!(
            "{shown}: recordings with and without Giac have different inputs"
        ));
    }
    Ok(if geo_kernel::giac_backend_active() {
        with_giac
    } else {
        file
    })
}

fn recording_inputs(text: &str) -> Result<serde_json::Value, String> {
    let mut json: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if let Some(cases) = json["cases"].as_array_mut() {
        for case in cases {
            if let Some(fields) = case.as_object_mut() {
                fields.remove("snapshots");
                // Run records the result of dispatch next to the input.
                // E.g. SetValue(c_1, 7) reports an unknown label only
                // without the Giac answer that creates c_1. Each pair of
                // outputs is still checked by its own replay.
                if let Some(steps) = fields.get_mut("steps").and_then(|v| v.as_array_mut()) {
                    for step in steps {
                        if step["action"] == "run" {
                            if let Some(result) = step.as_object_mut() {
                                result.remove("reported");
                                result.remove("message");
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(json)
}

/// Loads every golden file. Any malformed file or duplicate id is an error;
/// all problems are reported together.
pub fn load_all(root: &Path) -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    let mut errors = Vec::new();
    let mut seen = BTreeSet::new();
    for path in collect_paths(root)? {
        let shown = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{shown}: {e}"));
                continue;
            }
        };
        match recorded_file(root, &path, &text, &shown) {
            Ok(file) => {
                let dir = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str());
                for case in file.cases {
                    if !seen.insert(case.id.clone()) {
                        errors.push(format!("{shown}: duplicate case id `{}`", case.id));
                    }
                    if file.generator == "ggb-harness" && dir != Some(case.group.as_str()) {
                        errors.push(format!(
                            "{shown}: case `{}` has group `{}` but lives in `{}`",
                            case.id,
                            case.group,
                            dir.unwrap_or("?")
                        ));
                    }
                    cases.push(case);
                }
            }
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        restore_legacy_infinities(&mut cases)?;
        Ok(cases)
    } else {
        Err(errors.join("\n"))
    }
}

/// A value of a legacy file and the same value of its paired recording:
/// equal within the golden tolerance (the rounding of another platform),
/// the same infinity, or both NaN.
fn drift_agrees(p: f64, q: f64) -> bool {
    if p == 0.0 && q == 0.0 {
        // a signed zero can decide the sign of a later infinity
        return p.is_sign_negative() == q.is_sign_negative();
    }
    crate::compare::numbers_agree(p, q) || (p.is_nan() && q.is_nan())
}

fn check_drift(what: &str, p: f64, q: f64) -> Result<(), String> {
    if drift_agrees(p, q) {
        Ok(())
    } else {
        Err(format!("{what} {p:?} is recorded as {q:?}"))
    }
}

/// One legacy sample checked against the same position of the recording.
/// A legacy `null` takes the sign of a recorded infinity (`signed`, a schema
/// 4 recording) or is verified as NaN; finite values may drift within the
/// tolerance; anything else contradicts the legacy file. Returns the `null`
/// positions verified.
fn restore_sample(old: &mut Option<f64>, new: Option<f64>, signed: bool) -> Result<usize, String> {
    match (*old, new) {
        (None, None) => Ok(usize::from(signed)),
        (None, Some(v)) if signed && v.is_infinite() => {
            *old = Some(v);
            Ok(1)
        }
        (Some(p), Some(q)) if p.is_finite() && q.is_finite() => {
            check_drift("sample", p, q).map(|()| 0)
        }
        _ => Err(format!("sample {old:?} is recorded as {new:?}")),
    }
}

/// A coordinate pair of a legacy curve checked against the recording. A
/// legacy `None` stands for coordinates that are not all finite.
fn restore_curve_pair(
    old: &mut Option<(f64, f64)>,
    new: Option<(f64, f64)>,
    signed: bool,
) -> Result<usize, String> {
    let finite = |(x, y): (f64, f64)| x.is_finite() && y.is_finite();
    match (*old, new) {
        (None, None) => Ok(0),
        (None, Some(q)) if signed && !finite(q) => {
            *old = new;
            Ok(1)
        }
        (Some(p), Some(q)) if finite(p) && finite(q) => {
            check_drift("coordinate", p.0, q.0)?;
            check_drift("coordinate", p.1, q.1).map(|()| 0)
        }
        _ => Err(format!("coordinates {old:?} are recorded as {new:?}")),
    }
}

/// A legacy locus point checked against the recording coordinate by
/// coordinate: the harness writes each coordinate on its own, `null` (NaN
/// here, both for a `None` point) where it is not finite. Each legacy
/// `null` takes a recorded infinity (`signed`) or is verified as NaN.
fn restore_locus_point(
    old: &mut Option<(f64, f64)>,
    new: Option<(f64, f64)>,
    signed: bool,
) -> Result<usize, String> {
    let (ox, oy) = old.unwrap_or((f64::NAN, f64::NAN));
    let (nx, ny) = new.unwrap_or((f64::NAN, f64::NAN));
    let mut count = 0;
    let mut coordinate = |o: f64, n: f64| -> Result<f64, String> {
        if o.is_nan() && n.is_nan() {
            count += usize::from(signed);
            Ok(o)
        } else if o.is_nan() && signed && n.is_infinite() {
            count += 1;
            Ok(n)
        } else if o.is_finite() && n.is_finite() {
            check_drift("coordinate", o, n).map(|()| o)
        } else {
            Err(format!("locus point {old:?} is recorded as {new:?}"))
        }
    };
    let (x, y) = (coordinate(ox, nx)?, coordinate(oy, ny)?);
    if old.is_some() || !x.is_nan() || !y.is_nan() {
        *old = Some((x, y));
    }
    Ok(count)
}

/// The numbers, names and flags of an object that has no samples, in a
/// fixed order, to check a legacy object against its recording.
#[derive(Debug, PartialEq)]
enum Atom<'a> {
    Number(f64),
    Text(&'a str),
    Flag(Option<bool>),
}

fn atoms(d: &ExpectedData) -> Vec<Atom<'_>> {
    use Atom::Number as N;
    let pair = |(x, y): (f64, f64)| [N(x), N(y)];
    let mut out = Vec::new();
    match d {
        ExpectedData::Implicit {
            coefficients,
            equation,
            input_form,
        } => {
            out.extend(coefficients.iter().map(|row| N(row.len() as f64)));
            out.extend(coefficients.iter().flatten().map(|&v| N(v)));
            out.push(Atom::Text(equation));
            out.push(Atom::Flag(Some(*input_form)));
        }
        ExpectedData::Point { x, y } | ExpectedData::Vector { x, y } => out.extend(pair((*x, *y))),
        ExpectedData::Line { a, b, c } => out.extend([N(*a), N(*b), N(*c)]),
        ExpectedData::Segment { x1, y1, x2, y2 } => out.extend([N(*x1), N(*y1), N(*x2), N(*y2)]),
        ExpectedData::Circle { cx, cy, r } => out.extend([N(*cx), N(*cy), N(*r)]),
        ExpectedData::Number(v) => out.push(N(*v)),
        ExpectedData::Image | ExpectedData::Button => {}
        ExpectedData::Bool(b) => out.push(Atom::Flag(Some(*b))),
        ExpectedData::Ray { x, y, a, b, c } => out.extend([N(*x), N(*y), N(*a), N(*b), N(*c)]),
        ExpectedData::Text(t) => out.push(Atom::Text(t)),
        ExpectedData::Relation(reports) => out.extend(reports.iter().map(|r| Atom::Text(r))),
        ExpectedData::Polygon {
            vertices,
            area,
            signed_area,
        } => {
            out.push(N(vertices.len() as f64));
            out.extend(vertices.iter().flat_map(|&v| pair(v)));
            out.extend([N(*area), N(*signed_area)]);
        }
        ExpectedData::PolyLine { vertices, length } => {
            out.push(N(vertices.len() as f64));
            for v in vertices {
                match v {
                    Some(v) => out.extend(pair(*v)),
                    None => out.push(Atom::Flag(None)),
                }
            }
            out.push(N(*length));
        }
        ExpectedData::Conic {
            conic_type,
            matrix,
            parts,
        } => {
            out.push(Atom::Text(conic_type));
            out.extend(matrix.iter().map(|&v| N(v)));
            match parts {
                ConicParts::Central {
                    midpoint,
                    half_axes,
                    eigenvectors,
                } => {
                    out.extend(pair(*midpoint));
                    out.extend(pair(*half_axes));
                    out.extend(eigenvectors.iter().flat_map(|&v| pair(v)));
                }
                ConicParts::Parabola {
                    vertex,
                    p,
                    eigenvectors,
                } => {
                    out.extend(pair(*vertex));
                    out.push(N(*p));
                    out.extend(eigenvectors.iter().flat_map(|&v| pair(v)));
                }
                ConicParts::SinglePoint { point } => out.extend(pair(*point)),
                ConicParts::Lines { lines } => out.extend(lines.iter().flatten().map(|&v| N(v))),
                ConicParts::Empty => {}
            }
        }
        ExpectedData::Arc {
            value,
            conic_type,
            orientation,
            curve,
        } => {
            out.push(N(*value));
            out.push(Atom::Text(conic_type));
            out.push(Atom::Flag(*orientation));
            if let Some(a) = curve {
                out.extend([N(a.start), N(a.end), N(a.arc_length), N(a.area)]);
                out.extend(pair(a.midpoint));
                out.extend(pair(a.half_axes));
                out.extend(a.eigenvectors.iter().flat_map(|&v| pair(v)));
            }
        }
        // sampled data and lists are walked by `restore_data`
        ExpectedData::Curve { .. }
        | ExpectedData::Residual { .. }
        | ExpectedData::Function { .. }
        | ExpectedData::FunctionNVar(_)
        | ExpectedData::Pie { .. }
        | ExpectedData::Locus(_)
        | ExpectedData::Stroke(_)
        | ExpectedData::List(_) => unreachable!("sampled data has no atoms"),
    }
    out
}

/// Checks one defined legacy object against its recording, field by field
/// and sample by sample, and restores the signs of its `null` samples.
fn restore_data(old: &mut ExpectedData, new: &ExpectedData, signed: bool) -> Result<usize, String> {
    fn each<T, U>(
        old: &mut [T],
        new: &[U],
        mut restore: impl FnMut(&mut T, &U) -> Result<usize, String>,
    ) -> Result<usize, String> {
        if old.len() != new.len() {
            return Err(format!(
                "{} samples are recorded as {}",
                old.len(),
                new.len()
            ));
        }
        old.iter_mut().zip(new).map(|(o, n)| restore(o, n)).sum()
    }
    match (old, new) {
        (
            ExpectedData::Residual {
                samples: a,
                equation: ea,
                input_form: ua,
            },
            ExpectedData::Residual {
                samples: b,
                equation: eb,
                input_form: ub,
            },
        ) => {
            if ea != eb || ua != ub {
                return Err("implicit equation text or input form changed".into());
            }
            each(a, b, |o, n| restore_sample(o, *n, signed))
        }
        (ExpectedData::Function { samples: a }, ExpectedData::Function { samples: b }) => {
            each(a, b, |o, n| restore_sample(o, *n, signed))
        }
        (
            ExpectedData::Pie {
                center,
                radius,
                fractions: a,
            },
            ExpectedData::Pie {
                center: c,
                radius: r,
                fractions: b,
            },
        ) => {
            check_drift("center", center.0, c.0)?;
            check_drift("center", center.1, c.1)?;
            check_drift("radius", *radius, *r)?;
            each(a, b, |o, n| restore_sample(o, *n, signed))
        }
        (ExpectedData::FunctionNVar(a), ExpectedData::FunctionNVar(b)) => each(a, b, |o, n| {
            if !same_bits(&[o.0, o.1], &[n.0, n.1]) {
                return Err(format!(
                    "sample at {:?} is recorded at {:?}",
                    (o.0, o.1),
                    (n.0, n.1)
                ));
            }
            restore_sample(&mut o.2, n.2, signed)
        }),
        (
            ExpectedData::Curve {
                start,
                end,
                samples: a,
            },
            ExpectedData::Curve {
                start: s,
                end: e,
                samples: b,
            },
        ) => {
            check_drift("curve start", *start, *s)?;
            check_drift("curve end", *end, *e)?;
            each(a, b, |o, n| {
                // a sign moves only between identical parameters
                if o.0.to_bits() != n.0.to_bits() {
                    return Err(format!("curve parameter {} is recorded as {}", o.0, n.0));
                }
                restore_curve_pair(&mut o.1, n.1, signed)
            })
        }
        (ExpectedData::Locus(a), ExpectedData::Locus(b)) => each(a, b, |o, n| {
            if o.1 != n.1 {
                return Err("locus lineTo differs".into());
            }
            restore_locus_point(&mut o.0, n.0, signed)
        }),
        // A stroke records no infinite sample: its points must match exactly.
        (ExpectedData::Stroke(a), ExpectedData::Stroke(b)) => {
            if a == b {
                Ok(0)
            } else {
                Err("stroke points differ".into())
            }
        }
        (ExpectedData::List(_), _) | (_, ExpectedData::List(_)) => Err("list shapes differ".into()),
        (old, new) if std::mem::discriminant(old) == std::mem::discriminant(new) => {
            let (a, b) = (atoms(old), atoms(new));
            let agree = a.len() == b.len()
                && a.iter().zip(&b).all(|pair| match pair {
                    (Atom::Number(p), Atom::Number(q)) => drift_agrees(*p, *q),
                    (p, q) => p == q,
                });
            if agree {
                Ok(0)
            } else {
                Err(format!("{old:?} is recorded as {new:?}"))
            }
        }
        (old, new) => Err(format!("{old:?} is recorded as {new:?}")),
    }
}

/// Checks a legacy object against the same object of its paired recording
/// and restores what the recording supplies: the sign of an undefined
/// number of a schema 1 or 2 file, and, from a schema 4 recording, the
/// sign or NaN of each `null` sample. Returns the positions verified.
fn restore_object(old: &mut Expected, new: &Expected, signed: bool) -> Result<usize, String> {
    let kinds = old.kind == new.kind || (old.legacy_angle_number && new.kind == Kind::Angle);
    if !kinds {
        return Err(format!("a {} is recorded as a {}", old.kind, new.kind));
    }
    match (&mut old.data, &new.data) {
        (None, None) => Ok(0),
        (None, Some(ExpectedData::Number(value)))
            if old.kind == Kind::Number && value.is_infinite() =>
        {
            old.data = Some(ExpectedData::Number(*value));
            Ok(1)
        }
        (Some(ExpectedData::List(a)), Some(ExpectedData::List(b))) => {
            if a.len() != b.len() {
                return Err(format!("{} elements are recorded as {}", a.len(), b.len()));
            }
            a.iter_mut()
                .zip(b)
                .enumerate()
                .map(|(i, (old, new))| {
                    restore_object(old, new, signed).map_err(|e| format!("element {}: {e}", i + 1))
                })
                .sum()
        }
        (Some(a), Some(b)) => restore_data(a, b, signed),
        (old, new) => Err(format!(
            "defined {} is recorded as defined {}",
            old.is_some(),
            new.is_some()
        )),
    }
}

/// Whether two cases run the same input bit for bit: a step that sets +0
/// instead of -0 flips the sign of a later infinity, and `==` on numbers
/// treats them alike. The `Debug` form of an `f64` keeps its sign and bits.
fn same_inputs(a: &Case, b: &Case, omitted: Option<&str>) -> bool {
    let original = match omitted {
        None => a.script.as_slice(),
        Some(label) => {
            let Some((last, prefix)) = a.script.split_last() else {
                return false;
            };
            // Degree reads its input but does not change it. The companion
            // omits the last command because its expansion runs out of heap.
            if !last.split_once(" = ").is_some_and(|(output, rhs)| {
                output == label
                    && geo_kernel::script::split_call(rhs)
                        .is_some_and(|(command, args)| command == "Degree" && args.len() == 1)
            }) {
                return false;
            }
            prefix
        }
    };
    original == b.script
        && format!("{:?}", a.view) == format!("{:?}", b.view)
        && format!("{:?}", a.steps) == format!("{:?}", b.steps)
}

/// Checks every object of every legacy snapshot against the recording of
/// the same input and restores what the recording supplies. Returns the
/// positions verified.
fn restore_snapshots(
    old: &mut [BTreeMap<String, Expected>],
    new: &[BTreeMap<String, Expected>],
    signed: bool,
    omitted: Option<&str>,
) -> Result<usize, String> {
    if old.len() != new.len() {
        return Err("step counts differ".into());
    }
    let mut count = 0;
    for (step, (old, new)) in old.iter_mut().zip(new).enumerate() {
        if omitted.is_some_and(|label| !old.contains_key(label))
            || !old
                .keys()
                .filter(|label| Some(label.as_str()) != omitted)
                .eq(new.keys())
        {
            return Err(format!("step {step}: labels differ"));
        }
        for (label, expected) in old.iter_mut() {
            if Some(label.as_str()) == omitted {
                continue;
            }
            count += restore_object(expected, &new[label], signed)
                .map_err(|e| format!("`{step}:{label}`: {e}"))?;
        }
    }
    Ok(count)
}

/// A legacy undefined number can recover its sign only at the matching
/// position of a separately recorded case of schema 3 or later. A `null`
/// sample of a file before schema 4 recovers the sign of an infinity or is
/// verified as NaN at the matching position of a schema 4 recording. Every
/// object of every step must match its recording, so one agreeing object
/// cannot cover for a contradictory one.
fn restore_legacy_infinities(cases: &mut [Case]) -> Result<(), String> {
    const PAIRS: &str = include_str!("../../../tools/ggb-harness/cases/legacy-infinity.txt");
    let positions: BTreeMap<_, _> = cases
        .iter()
        .enumerate()
        .map(|(i, case)| (case.id.clone(), i))
        .collect();
    for pair in PAIRS.lines() {
        let fields: Vec<_> = pair.split_ascii_whitespace().collect();
        let (old, new, omitted) = match *fields.as_slice() {
            [old, new] => (old, new, None),
            [old, new, label] => (old, new, Some(label)),
            _ => return Err(format!("invalid legacy infinity pair {pair}")),
        };
        let (&old_pos, &new_pos) = positions
            .get(old)
            .zip(positions.get(new))
            .ok_or_else(|| format!("missing case in legacy infinity pair {pair}"))?;
        let recording = &cases[new_pos];
        let legacy = &cases[old_pos];
        if recording.schema < 3 || recording.generator != "ggb-harness" {
            return Err(format!("unexpected formats in legacy infinity pair {pair}"));
        }
        if !same_inputs(legacy, recording, omitted) {
            return Err(format!("inputs differ in legacy infinity pair {pair}"));
        }
        // A legacy file re-recorded in schema 4 carries its own signs, so
        // its pair is stale and goes.
        if legacy.schema >= 4 {
            return Err(format!(
                "legacy infinity pair {pair}: `{old}` is recorded in schema {}, remove the pair",
                legacy.schema
            ));
        }
        if !matches!(legacy.schema, 1 | 2) {
            return Err(format!("unexpected formats in legacy infinity pair {pair}"));
        }
        let signed = recording.schema >= 4;
        let snapshots = recording.snapshots.clone();
        let count = restore_snapshots(&mut cases[old_pos].snapshots, &snapshots, signed, omitted)
            .map_err(|e| format!("legacy infinity pair {pair}, {e}"))?;
        if count == 0 {
            return Err(format!("no legacy infinity positions verified by {pair}"));
        }
    }
    Ok(())
}

/// A label `c_n` of the arbitrary constant of a CAS answer, which the
/// harness omits unless it tracks all live labels.
fn is_arbitrary_constant_label(label: &str) -> bool {
    let index = label
        .strip_prefix("c_{")
        .and_then(|rest| rest.strip_suffix('}'))
        .or_else(|| label.strip_prefix("c_"));
    index.is_some_and(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"schema":1,"generator":"format-sample","upstream_commit":null,
      "cases":[{"id":"x","group":"g","script":["A = (0, 0)"],
      "steps":[{"action":"initial"}],
      "snapshots":[{"A":{"type":"point","defined":true,"x":0.0,"y":0.0}}]}]}"#;

    #[test]
    fn native_and_plain_recordings_must_share_every_input() {
        let plain = r#"{"cases":[{"script":["n = 2"],"steps":[{"action":"run","line":"SetValue(c_1, 7)","reported":true,"message":"missing"}],"snapshots":[{}]}]}"#;
        let native = plain
            .replace("true", "false")
            .replace("\"missing\"", "null")
            .replace("[{}]", "[]");
        let inputs = recording_inputs(plain).unwrap();
        assert_eq!(recording_inputs(&native).unwrap(), inputs);
        for changed in [
            native.replace("n = 2", "n = 3"),
            native.replace("c_1, 7", "c_2, 7"),
            native.replace("run", "click"),
        ] {
            assert_ne!(recording_inputs(&changed).unwrap(), inputs);
        }
    }

    #[test]
    fn accepts_a_valid_file() {
        assert_eq!(parse_file(GOOD, "t").unwrap().cases.len(), 1);
    }

    #[test]
    fn malformed_files_fail_loudly() {
        for bad in [
            "not json",
            &GOOD.replace("\"schema\":1", "\"schema\":6"),
            &GOOD.replace("\"y\":0.0", "\"z\":0.0"),
            &GOOD.replace("\"initial\"", "\"teleport\""),
            &GOOD.replace("\"A\":{", "\"B\":{"),
            &GOOD.replace("\"snapshots\":[", "\"snapshots\":[{},"),
            &GOOD.replace("\"cases\"", "\"extra\":1,\"cases\""),
            &GOOD.replace(
                "\"defined\":true,\"x\":0.0,\"y\":0.0",
                "\"defined\":false,\"x\":0.0",
            ),
        ] {
            assert!(parse_file(bad, "t").is_err(), "accepted: {bad}");
        }
    }

    #[test]
    fn an_infinite_line_coefficient_is_recorded_only_from_schema_5() {
        let line = r#"{"type":"line","defined":true,"a":{"infinity":-1},"b":1.0,"c":0.0}"#;
        let mut e = serde_json::from_str::<Expected>(line).unwrap();
        assert_eq!(
            e.data,
            Some(ExpectedData::Line {
                a: f64::NEG_INFINITY,
                b: 1.0,
                c: 0.0
            })
        );
        assert!(e.set_encoding(encoding(4).unwrap()).is_err());
        assert!(e.set_encoding(encoding(5).unwrap()).is_ok());
        let bad = r#"{"type":"line","defined":true,"a":{"infinity":2},"b":1.0,"c":0.0}"#;
        assert!(serde_json::from_str::<Expected>(bad).is_err());
    }

    #[test]
    fn an_infinite_number_is_recorded_only_from_schema_3() {
        let parse = |json: &str| serde_json::from_str::<Expected>(json);
        let plus = parse(r#"{"type":"number","defined":true,"infinity":1}"#).unwrap();
        assert_eq!(plus.data, Some(ExpectedData::Number(f64::INFINITY)));
        let minus = parse(r#"{"type":"number","defined":true,"infinity":-1}"#).unwrap();
        assert_eq!(minus.data, Some(ExpectedData::Number(f64::NEG_INFINITY)));
        for bad in [
            r#"{"type":"number","defined":true,"infinity":0}"#,
            r#"{"type":"number","defined":true,"infinity":1,"value":1.0}"#,
            r#"{"type":"number","defined":false,"infinity":1}"#,
            r#"{"type":"angle","defined":true,"infinity":1}"#,
            r#"{"type":"vector","defined":true,"infinity":1}"#,
        ] {
            assert!(parse(bad).is_err(), "accepted: {bad}");
        }
    }

    /// A file of `schema` with one snapshot holding `object` as `f`.
    fn file_with(schema: u32, object: &str) -> String {
        format!(
            r#"{{"schema":{schema},"generator":"format-sample","upstream_commit":null,
              "cases":[{{"id":"x","group":"g","script":["f(x) = 1 / x"],
              "steps":[{{"action":"initial"}}],"snapshots":[{{"f":{object}}}]}}]}}"#
        )
    }

    fn function_with(value: &str) -> String {
        let samples: Vec<String> = SAMPLE_XS
            .iter()
            .map(|x| format!("[{x:?}, {}]", if *x == 0.0 { value } else { "1.0" }))
            .collect();
        format!(
            r#"{{"type":"function","defined":true,"samples":[{}]}}"#,
            samples.join(",")
        )
    }

    #[test]
    fn infinite_samples_carry_their_sign_from_schema_4() {
        let at_zero = |text: &str| {
            let file = parse_file(text, "t").unwrap();
            match &file.cases[0].snapshots[0]["f"].data {
                Some(ExpectedData::Function { samples }) => samples[5],
                other => panic!("not a function: {other:?}"),
            }
        };
        let plus = function_with(r#"{"infinity":1}"#);
        let minus = function_with(r#"{"infinity":-1}"#);
        assert_eq!(at_zero(&file_with(4, &plus)), Some(f64::INFINITY));
        assert_eq!(at_zero(&file_with(4, &minus)), Some(f64::NEG_INFINITY));
        assert_eq!(at_zero(&file_with(4, &function_with("null"))), None);
        assert_eq!(at_zero(&file_with(3, &function_with("null"))), None);
        // older schemas only know `null` for a value that is not finite
        for schema in 1..=3 {
            assert!(parse_file(&file_with(schema, &plus), "t").is_err());
        }
        for bad in [
            r#"{"infinity":0}"#,
            r#"{"infinity":1,"x":1}"#,
            r#"{}"#,
            "true",
        ] {
            assert!(
                parse_file(&file_with(4, &function_with(bad)), "t").is_err(),
                "{bad}"
            );
        }
        // the verified t-pairs keep the schema 2 encoding
        let value: serde_json::Value = serde_json::from_str(&plus).unwrap();
        assert!(expected_from_json(&value).is_err());
    }

    /// A curve on [`start`, 1] sampled at the harness's parameters: `first`
    /// at the start and `rest` at every other parameter.
    fn curve_json(start: f64, first: &str, rest: &str) -> String {
        let samples: Vec<String> = CURVE_FRACTIONS
            .iter()
            .enumerate()
            .map(|(i, fraction)| {
                let t = start + (1.0 - start) * fraction;
                format!("[{t:?},{}]", if i == 0 { first } else { rest })
            })
            .collect();
        format!(
            r#"{{"type":"curve","defined":true,"start":{start:?},"end":1.0,"samples_curve":[{}]}}"#,
            samples.join(",")
        )
    }

    #[test]
    fn curve_samples_sit_at_the_harness_parameters() {
        let good = curve_json(-1.0, "[1.0,2.0]", "[1.0,2.0]");
        assert!(parse_file(&file_with(4, &good), "t").is_ok());
        // the midpoint of [-1, 1] is +0, never -0
        let forged = good.replace("[0.0,[1.0,2.0]]", "[-0.0,[1.0,2.0]]");
        assert_ne!(forged, good);
        assert!(parse_file(&file_with(4, &forged), "t").is_err());
        let shifted = good.replace("[0.0,[1.0,2.0]]", "[5e-10,[1.0,2.0]]");
        assert!(parse_file(&file_with(4, &shifted), "t").is_err());
        // a function is sampled at +0 too
        let samples: Vec<String> = SAMPLE_XS.iter().map(|x| format!("[{x:?},1.0]")).collect();
        let function = format!(
            r#"{{"type":"function","defined":true,"samples":[{}]}}"#,
            samples.join(",")
        );
        assert!(parse_file(&file_with(4, &function), "t").is_ok());
        let forged = function.replace("[0.0,1.0]", "[-0.0,1.0]");
        assert_ne!(forged, function);
        assert!(parse_file(&file_with(4, &forged), "t").is_err());
    }

    #[test]
    fn curve_pie_and_locus_coordinates_carry_their_sign_from_schema_4() {
        let curve = curve_json(0.0, r#"[{"infinity":-1},null]"#, "[1.0,2.0]");
        let curve = curve.as_str();
        let file = parse_file(&file_with(4, curve), "t").unwrap();
        let Some(ExpectedData::Curve { samples, .. }) = &file.cases[0].snapshots[0]["f"].data
        else {
            panic!("not a curve");
        };
        let (x, y) = samples[0].1.unwrap();
        assert!(x == f64::NEG_INFINITY && y.is_nan());
        assert_eq!(samples[1].1, Some((1.0, 2.0)));
        assert!(parse_file(&file_with(3, curve), "t").is_err());
        let legacy = curve_json(0.0, "null", "[1.0,2.0]");
        assert!(parse_file(&file_with(3, &legacy), "t").is_ok());
        // schema 4 always writes the coordinate pair
        assert!(parse_file(&file_with(4, &legacy), "t").is_err());

        let pie = r#"{"type":"piechart","defined":true,"center":[0.0,0.0],"radius":1.0,
            "fractions":[null,{"infinity":1}]}"#;
        let file = parse_file(&file_with(4, pie), "t").unwrap();
        let Some(ExpectedData::Pie { fractions, .. }) = &file.cases[0].snapshots[0]["f"].data
        else {
            panic!("not a pie chart");
        };
        assert_eq!(fractions, &[None, Some(f64::INFINITY)]);
        assert!(parse_file(&file_with(3, pie), "t").is_err());

        let locus = r#"{"type":"locus","defined":true,
            "points":[[{"infinity":1},2.0,false],[null,null,true]]}"#;
        let file = parse_file(&file_with(4, locus), "t").unwrap();
        let Some(ExpectedData::Locus(points)) = &file.cases[0].snapshots[0]["f"].data else {
            panic!("not a locus");
        };
        assert_eq!(points[0], (Some((f64::INFINITY, 2.0)), false));
        assert_eq!(points[1], (None, true));
        assert!(parse_file(&file_with(3, locus), "t").is_err());
        // the harness writes each coordinate on its own
        let single = r#"{"type":"locus","defined":true,
            "points":[[null,{"infinity":1},false],[1.0,null,true]]}"#;
        let file = parse_file(&file_with(4, single), "t").unwrap();
        let Some(ExpectedData::Locus(points)) = &file.cases[0].snapshots[0]["f"].data else {
            panic!("not a locus");
        };
        assert!(matches!(points[0].0, Some((x, y)) if x.is_nan() && y == f64::INFINITY));
        assert!(matches!(points[1].0, Some((x, y)) if x == 1.0 && y.is_nan()));
        assert!(parse_file(&file_with(3, single), "t").is_err());
        // the harness writes a single null coordinate in legacy files too
        let legacy_single = r#"{"type":"locus","defined":true,"points":[[null,1.0,false]]}"#;
        let file = parse_file(&file_with(2, legacy_single), "t").unwrap();
        let Some(ExpectedData::Locus(points)) = &file.cases[0].snapshots[0]["f"].data else {
            panic!("not a locus");
        };
        assert!(matches!(points[0].0, Some((x, y)) if x.is_nan() && y == 1.0));

        // list replay compares a curve element by its bounds only
        let element = curve_json(-1.0, "[1.0,2.0]", r#"[0.0,{"infinity":1}]"#);
        let list = format!(r#"{{"type":"list","defined":true,"elements":[{element}]}}"#);
        assert!(parse_file(&file_with(4, &element), "t").is_ok());
        assert!(parse_file(&file_with(4, &list), "t").is_err());
        let bounds = r#"{"type":"list","defined":true,"elements":[{"type":"curve",
            "defined":true,"start":-1.0,"end":1.0}]}"#;
        assert!(parse_file(&file_with(4, bounds), "t").is_ok());
    }

    fn function(samples: &[Option<f64>]) -> Expected {
        Expected {
            kind: Kind::Function,
            data: Some(ExpectedData::Function {
                samples: samples.to_vec(),
            }),
            legacy_angle_number: false,
        }
    }

    fn curve(samples: &[CurveSample]) -> Expected {
        Expected {
            kind: Kind::Curve,
            data: Some(ExpectedData::Curve {
                start: 0.0,
                end: 1.0,
                samples: samples.to_vec(),
            }),
            legacy_angle_number: false,
        }
    }

    #[test]
    fn legacy_null_samples_take_the_signed_recording() {
        let mut legacy = function(&[None, None, Some(1.0)]);
        let recorded = function(&[Some(f64::NEG_INFINITY), None, Some(1.0 + 1e-15)]);
        assert_eq!(restore_object(&mut legacy, &recorded, true), Ok(2));
        assert_eq!(
            legacy,
            function(&[Some(f64::NEG_INFINITY), None, Some(1.0)])
        );
        // a value on one side only contradicts the legacy file, and a finite
        // value may drift within the tolerance only
        for (old, new) in [
            (None, Some(2.0)),
            (Some(2.0), None),
            (Some(2.0), Some(f64::INFINITY)),
            (Some(2.0), Some(2.0 + 1e-6)),
        ] {
            let mut sample = old;
            assert!(
                restore_sample(&mut sample, new, true).is_err(),
                "{old:?} {new:?}"
            );
        }
        // a schema 3 recording has no sign to give
        let mut sample = None;
        assert!(restore_sample(&mut sample, Some(f64::INFINITY), false).is_err());
        assert_eq!(restore_sample(&mut sample, None, false), Ok(0));
    }

    #[test]
    fn legacy_curve_signs_need_the_same_parameters() {
        let recorded = curve(&[(0.0, Some((f64::INFINITY, 0.0))), (1.0, Some((1.0, 1.0)))]);
        let mut legacy = curve(&[(0.0, None), (1.0, Some((1.0, 1.0)))]);
        assert_eq!(restore_object(&mut legacy, &recorded, true), Ok(1));
        assert_eq!(legacy, recorded);
        // the sign of t = 1 must not move to t = 0
        let mut moved = curve(&[(0.0, None), (1.0, Some((1.0, 1.0)))]);
        let other = curve(&[(1.0, Some((f64::INFINITY, 2.0))), (1.0, Some((1.0, 1.0)))]);
        assert!(restore_object(&mut moved, &other, true).is_err());
        // nor between curves of other bounds
        // a parameter shifted within the tolerance is still another point
        let mut shifted_t = curve(&[(-5e-10, None)]);
        let at_zero = curve(&[(0.0, Some((f64::INFINITY, 2.0)))]);
        assert!(restore_object(&mut shifted_t, &at_zero, true).is_err());
        let mut bounds = curve(&[(0.0, None)]);
        let mut shifted = curve(&[(0.0, Some((f64::INFINITY, 0.0)))]);
        if let Some(ExpectedData::Curve { end, .. }) = &mut shifted.data {
            *end = 2.0;
        }
        assert!(restore_object(&mut bounds, &shifted, true).is_err());
        // finite coordinates where the legacy file has none contradict it
        let mut finite = curve(&[(0.0, None)]);
        assert!(restore_object(&mut finite, &curve(&[(0.0, Some((1.0, 2.0)))]), true).is_err());
    }

    #[test]
    fn every_object_of_a_pair_must_match_its_recording() {
        let snapshot =
            |f: Expected, g: Expected| BTreeMap::from([("f".to_string(), f), ("g".to_string(), g)]);
        let recorded = [snapshot(
            function(&[Some(f64::INFINITY)]),
            function(&[Some(1.0)]),
        )];
        let mut legacy = [snapshot(function(&[None]), function(&[Some(1.0)]))];
        assert_eq!(restore_snapshots(&mut legacy, &recorded, true, None), Ok(1));
        // an undefined g contradicts the recording even though f verifies
        let undefined = Expected {
            kind: Kind::Function,
            data: None,
            legacy_angle_number: false,
        };
        let mut contradictory = [snapshot(function(&[None]), undefined)];
        assert!(restore_snapshots(&mut contradictory, &recorded, true, None).is_err());
        // so does a missing label or a point that moved
        let mut missing = [BTreeMap::from([("f".to_string(), function(&[None]))])];
        assert!(restore_snapshots(&mut missing, &recorded, true, None).is_err());
        let point = |x: f64| Expected {
            kind: Kind::Point,
            data: Some(ExpectedData::Point { x, y: 0.0 }),
            legacy_angle_number: false,
        };
        assert_eq!(
            restore_object(&mut point(1.0), &point(1.0 + 1e-13), true),
            Ok(0)
        );
        assert!(restore_object(&mut point(1.0), &point(1.1), true).is_err());
        // a signed zero decides the sign of a later infinity
        assert_eq!(restore_object(&mut point(-0.0), &point(-0.0), true), Ok(0));
        assert!(restore_object(&mut point(0.0), &point(-0.0), true).is_err());
    }

    #[test]
    fn pair_inputs_must_agree_bit_for_bit() {
        let case = |value: &str| {
            let text = format!(
                r#"{{"schema":2,"generator":"format-sample","upstream_commit":null,
                  "cases":[{{"id":"x","group":"g","script":["a = 1","r = 1 / a"],
                  "steps":[{{"action":"initial"}},
                    {{"action":"set_number","label":"a","value":{value}}}],
                  "snapshots":[{{"a":{{"type":"number","defined":true,"value":1.0}},
                    "r":{{"type":"number","defined":true,"value":1.0}}}},
                  {{"a":{{"type":"number","defined":true,"value":{value}}},
                    "r":{{"type":"number","defined":false}}}}]}}]}}"#
            );
            parse_file(&text, "t").unwrap().cases.remove(0)
        };
        assert!(same_inputs(&case("0.0"), &case("0.0"), None));
        assert!(!same_inputs(&case("0.0"), &case("-0.0"), None));
    }

    #[test]
    fn legacy_locus_points_take_the_signed_recording() {
        let locus = |points: Vec<LocusPoint>| Expected {
            kind: Kind::Locus,
            data: Some(ExpectedData::Locus(points)),
            legacy_angle_number: false,
        };
        let recorded = locus(vec![
            (Some((f64::INFINITY, f64::NAN)), true),
            (None, false),
            (Some((1.0, 2.0)), true),
        ]);
        let mut legacy = locus(vec![(None, true), (None, false), (Some((1.0, 2.0)), true)]);
        // one restored and three verified null coordinates
        assert_eq!(restore_object(&mut legacy, &recorded, true), Ok(4));
        let Some(ExpectedData::Locus(points)) = &legacy.data else {
            panic!("not a locus");
        };
        assert!(matches!(points[0].0, Some((x, y)) if x == f64::INFINITY && y.is_nan()));
        // a legacy point with one null coordinate keeps its finite one
        let mut single = locus(vec![(Some((f64::NAN, 1.0)), false)]);
        let infinite = locus(vec![(Some((f64::NEG_INFINITY, 1.0)), false)]);
        assert_eq!(restore_object(&mut single, &infinite, true), Ok(1));
        assert_eq!(single, infinite);
        let mut single = locus(vec![(Some((f64::NAN, 1.0)), false)]);
        let finite = locus(vec![(Some((2.0, 1.0)), false)]);
        assert!(restore_object(&mut single, &finite, true).is_err());
        // a legacy null point covers both coordinates, and lineTo must match
        for bad in [
            locus(vec![
                (Some((f64::INFINITY, 1.0)), true),
                (None, false),
                (Some((1.0, 2.0)), true),
            ]),
            locus(vec![(None, false), (None, false), (Some((1.0, 2.0)), true)]),
            locus(vec![(None, true), (None, false), (Some((1.5, 2.0)), true)]),
        ] {
            let mut legacy = locus(vec![(None, true), (None, false), (Some((1.0, 2.0)), true)]);
            assert!(restore_object(&mut legacy, &bad, true).is_err());
        }
    }

    #[test]
    fn booleans_carry_one_truth_value() {
        let parse = |json: &str| serde_json::from_str::<Expected>(json);
        let t = parse(r#"{"type":"boolean","defined":true,"value":true}"#).unwrap();
        assert_eq!(t.kind, Kind::Boolean);
        assert_eq!(t.data, Some(ExpectedData::Bool(true)));
        let f = parse(r#"{"type":"boolean","defined":true,"value":false}"#).unwrap();
        assert_eq!(f.data, Some(ExpectedData::Bool(false)));
        let u = parse(r#"{"type":"boolean","defined":false}"#).unwrap();
        assert_eq!((u.kind, u.data), (Kind::Boolean, None));
        for bad in [
            // a number instead of a truth value
            r#"{"type":"boolean","defined":true,"value":1.0}"#,
            // an extra field
            r#"{"type":"boolean","defined":true,"value":true,"x":1.0}"#,
            // an undefined boolean carries no value
            r#"{"type":"boolean","defined":false,"value":true}"#,
            // the value is missing
            r#"{"type":"boolean","defined":true}"#,
            // a truth value in a numeric field
            r#"{"type":"number","defined":true,"value":true}"#,
        ] {
            assert!(parse(bad).is_err(), "accepted: {bad}");
        }
    }

    #[test]
    fn vectors_and_rays_carry_their_fields() {
        let parse = |json: &str| serde_json::from_str::<Expected>(json);
        let v = parse(r#"{"type":"vector","defined":true,"x":1.0,"y":-2.0}"#).unwrap();
        assert_eq!(v.kind, Kind::Vector);
        assert_eq!(v.data, Some(ExpectedData::Vector { x: 1.0, y: -2.0 }));
        let r = parse(r#"{"type":"ray","defined":true,"x":1.0,"y":2.0,"a":-4.0,"b":3.0,"c":-2.0}"#)
            .unwrap();
        assert_eq!(
            r.data,
            Some(ExpectedData::Ray {
                x: 1.0,
                y: 2.0,
                a: -4.0,
                b: 3.0,
                c: -2.0
            })
        );
        assert_eq!(
            parse(r#"{"type":"ray","defined":false}"#).unwrap().kind,
            Kind::Ray
        );
        // A ray needs its start point, a vector exactly x and y.
        assert!(parse(r#"{"type":"ray","defined":true,"a":-4.0,"b":3.0,"c":-2.0}"#).is_err());
        assert!(parse(r#"{"type":"vector","defined":true,"x":1.0,"y":2.0,"z":0.0}"#).is_err());
    }

    #[test]
    fn functions_carry_their_samples() {
        let parse = |json: &str| serde_json::from_str::<Expected>(json);
        let pairs = |ys: &[&str]| -> String {
            let xs = SAMPLE_XS
                .iter()
                .zip(ys)
                .map(|(x, y)| format!("[{x:?}, {y}]"));
            format!(
                r#"{{"type":"function","defined":true,"samples":[{}]}}"#,
                xs.collect::<Vec<_>>().join(",")
            )
        };
        let mut ys = vec!["1.5"; 11];
        ys[3] = "null";
        let f = parse(&pairs(&ys)).unwrap();
        assert_eq!(f.kind, Kind::Function);
        let Some(ExpectedData::Function { samples }) = f.data else {
            panic!("no samples");
        };
        assert_eq!(samples.len(), 11);
        assert_eq!(samples[3], None);
        assert_eq!(samples[4], Some(1.5));
        let undefined = parse(r#"{"type":"function","defined":false}"#).unwrap();
        assert_eq!((undefined.kind, undefined.data), (Kind::Function, None));
        // exactly the sample points, in order
        assert!(parse(&pairs(&ys[..10])).is_err());
        let swapped = pairs(&ys).replacen("[-8.0", "[-7.0", 1);
        assert!(parse(&swapped).is_err());
        assert!(parse(r#"{"type":"function","defined":true}"#).is_err());
        assert!(parse(r#"{"type":"function","defined":false,"samples":[]}"#).is_err());
        assert!(parse(r#"{"type":"number","defined":true,"value":1.0,"samples":[]}"#).is_err());
        assert!(parse(r#"{"type":"function","defined":true,"value":1.0}"#).is_err());
        assert_eq!(
            script_labels(&["f(x) = x^2".to_string(), "v = f(2)".to_string()]),
            set(&["f", "v"])
        );
    }

    #[test]
    fn transformed_polygon_sides_are_created_labels() {
        let script = vec![
            "A = (4.7, -3.93)".to_string(),
            "B = (-7.04, -4.69)".to_string(),
            "E = (4.14, 4.51)".to_string(),
            "p = Polygon(A, B, E)".to_string(),
            "Q = (0.71, -2.15)".to_string(),
            "m = Mirror(p, Q)".to_string(),
        ];
        let names = PolygonNames::of(&script, |l| {
            (l == "A" || l == "B" || l == "E" || l == "Q").then_some(Kind::Point)
        });
        assert!(names.segment("a'"));
        assert!(names.segment("b'"));
        assert!(names.segment("e'"));
    }

    fn check_keys_(keys: &BTreeSet<String>, labels: &BTreeSet<String>) -> Result<(), String> {
        check_keys(keys, labels, |_| false)
    }

    #[test]
    fn polygons_and_polylines_carry_lists_of_vertices() {
        let parse = |json: &str| serde_json::from_str::<Expected>(json);
        let p = parse(
            r#"{"type":"polygon","defined":true,"vertices":[[0.0,0.0],[4.0,0.0],[0.0,3.0]],
                "area":6.0,"signed_area":6.0}"#,
        )
        .unwrap();
        assert_eq!(
            p.data,
            Some(ExpectedData::Polygon {
                vertices: vec![(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)],
                area: 6.0,
                signed_area: 6.0
            })
        );
        let l = parse(
            r#"{"type":"polyline","defined":true,"vertices":[[0.0,0.0],null,[3.0,4.0]],
                "length":0.0}"#,
        )
        .unwrap();
        assert_eq!(
            l.data,
            Some(ExpectedData::PolyLine {
                vertices: vec![Some((0.0, 0.0)), None, Some((3.0, 4.0))],
                length: 0.0
            })
        );
        assert_eq!(
            parse(r#"{"type":"polygon","defined":false}"#).unwrap().kind,
            Kind::Polygon
        );
        for bad in [
            // a polygon has no holes
            r#"{"type":"polygon","defined":true,"vertices":[null],"area":0.0,"signed_area":0.0}"#,
            r#"{"type":"polygon","defined":true,"vertices":[[1.0]],"area":0.0,"signed_area":0.0}"#,
            r#"{"type":"polygon","defined":true,"vertices":[],"area":0.0}"#,
            r#"{"type":"polygon","defined":true,"vertices":0.0,"area":0.0,"signed_area":0.0}"#,
            r#"{"type":"polyline","defined":true,"vertices":[[0.0,"x"]],"length":0.0}"#,
            r#"{"type":"point","defined":true,"x":[0.0],"y":0.0}"#,
        ] {
            assert!(parse(bad).is_err(), "accepted: {bad}");
        }
    }

    #[test]
    fn polygon_lines_allow_the_labels_of_sides_and_vertices() {
        let file = |script: &str, extra: &str| {
            format!(
                r#"{{"schema":1,"generator":"g","upstream_commit":null,
                  "cases":[{{"id":"x","group":"g","script":["A = (0, 0)",{script}],
                  "steps":[{{"action":"initial"}}],
                  "snapshots":[{{"A":{{"type":"point","defined":true,"x":0.0,"y":0.0}},
                    "p":{{"type":"polygon","defined":false}},{extra}}}]}}]}}"#
            )
        };
        let side = r#""a_1":{"type":"segment","defined":false}"#;
        let point = r#""C":{"type":"point","defined":false}"#;
        let number = r#""n":{"type":"number","defined":false}"#;
        let odd = r#""a_x":{"type":"segment","defined":false}"#;
        let polygon = r#""p = Polygon(A, A)""#;
        let regular = r#""p = Polygon(A, A, 4)""#;
        let other = r#""p = PolyLine(A, A)""#;
        assert!(parse_file(&file(polygon, side), "t").is_ok());
        // a polygon from points creates no point, a regular one may
        assert!(parse_file(&file(polygon, point), "t").is_err());
        assert!(parse_file(&file(regular, point), "t").is_ok());
        // `x_1` is not a default segment label, and no vertex is `X`
        let x_side = r#""x_1":{"type":"segment","defined":false}"#;
        assert!(parse_file(&file(regular, side), "t").is_ok());
        assert!(parse_file(&file(regular, x_side), "t").is_err());
        assert!(parse_file(&file(polygon, x_side), "t").is_err());
        assert!(parse_file(&file(polygon, number), "t").is_err());
        assert!(parse_file(&file(polygon, odd), "t").is_err());
        assert!(parse_file(&file(other, side), "t").is_err());
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn plain_labels_are_accepted() {
        assert!(check_keys_(&set(&["A", "c", "t"]), &set(&["A", "c", "t"])).is_ok());
    }

    #[test]
    fn indexed_outputs_replace_their_label() {
        let labels = set(&["P", "c", "t"]);
        assert!(check_keys_(&set(&["P", "c", "t_{1}", "t_{2}"]), &labels).is_ok());
        assert!(check_keys_(&set(&["P", "c", "t_{1}"]), &labels).is_ok());
        let labels = set(&["P", "c", "b_1", "b"]);
        assert!(check_keys_(&set(&["P", "c", "b_1", "b_{2}", "b_{3}"]), &labels).is_ok());
        // A label that is itself a key keeps it; `t_{1}` written in the
        // script is a plain label.
        assert!(check_keys_(&set(&["t_{1}"]), &set(&["t_{1}"])).is_ok());
    }

    #[test]
    fn unexpected_keys_are_rejected() {
        let labels = set(&["P", "c", "t"]);
        for keys in [
            &["P", "c", "t", "u"][..],
            &["P", "c", "t", "t_{1}"],
            &["P", "c"],
            &["P", "c", "t_{0}"],
            &["P", "c", "t_{01}"],
            &["P", "c", "t_{}"],
            &["P", "c", "t_1"],
            &["P", "c", "t_{x}"],
        ] {
            assert!(
                check_keys_(&set(keys), &labels).is_err(),
                "accepted {keys:?}"
            );
        }
    }

    #[test]
    fn polygon_lines_allow_only_the_labels_they_can_give() {
        let script = |lines: &[&str]| lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let kinds = |label: &str| match label {
            "A" | "B" | "C" | "Pa" | "inf" => Some(Kind::Point),
            "n" => Some(Kind::Number),
            _ => None,
        };
        // a polygon from points: sides named after its vertices
        let names = PolygonNames::of(&script(&["p = Polygon(A, B, C)"]), kinds);
        for key in ["a", "b", "c", "a_1", "c_{12}"] {
            assert!(names.segment(key), "{key}");
        }
        for key in ["f", "d", "a_0", "a_{01}", "ab", "a_x"] {
            assert!(!names.segment(key), "{key}");
        }
        assert!(!names.point("D"));
        // a longer vertex label: itself in lower case, or a default label
        let names = PolygonNames::of(&script(&["p = Polygon(Pa, B)"]), kinds);
        for key in ["pa", "b_1", "f", "e_2"] {
            assert!(names.segment(key), "{key}");
        }
        assert!(!names.segment("pa_1") && !names.segment("u"));
        // a regular polygon: default point and segment labels
        for line in [
            "p = Polygon(A, B, 4)",
            "p = Polygon(A, B, n)",
            "p = Polygon(A, B, -2.5)",
        ] {
            let names = PolygonNames::of(&script(&[line]), kinds);
            for key in ["C", "Z", "D_1", "W_{10}"] {
                assert!(names.point(key), "{line}: {key}");
            }
            assert!(!names.point("X") && !names.point("Y"), "{line}");
            assert!(names.segment("f") && names.segment("e_{3}"), "{line}");
            assert!(!names.segment("o") && !names.segment("u"), "{line}");
        }
        // a recorded label wins over a number word
        let names = PolygonNames::of(&script(&["p = Polygon(A, B, inf)"]), kinds);
        assert!(!names.point("C") && names.segment("inf") && names.segment("f"));
        assert!(!names.segment("u_1") && !names.segment("in"));
        // `Polygon(A)` and other commands create nothing
        let names = PolygonNames::of(&script(&["p = Polygon(A)", "s = Segment(A, B)"]), kinds);
        assert!(!names.segment("a") && !names.segment("f"));
    }

    #[test]
    fn indexed_keys_need_a_matching_script_label() {
        assert!(check_keys_(&set(&["P", "c", "s_{1}"]), &set(&["P", "c", "t"])).is_err());
        // Both labels are present, so nothing was replaced.
        assert!(check_keys_(&set(&["P", "c", "c_{1}"]), &set(&["P", "c"])).is_err());
    }

    #[test]
    fn a_restored_snapshot_must_bring_back_every_deleted_label() {
        let mut case = parse_file(GOOD, "t").unwrap().cases.pop().unwrap();
        case.steps.extend([
            Step::Delete {
                label: "A".to_string(),
            },
            Step::Undo,
            Step::Redo,
            Step::Undo,
        ]);
        let full = case.snapshots[0].clone();
        case.snapshots
            .extend([BTreeMap::new(), full.clone(), BTreeMap::new(), full.clone()]);
        validate_case(&case).unwrap();
        for index in [2, 3, 4] {
            let mut broken = case.clone();
            broken.snapshots[index].clear();
            if index == 3 {
                broken.snapshots[index] = full.clone();
            }
            assert!(validate_case(&broken).is_err());
        }
        case.snapshots[4].insert("X".into(), full["A"].clone());
        assert!(validate_case(&case).is_err());
    }

    #[test]
    fn only_a_newly_named_contact_can_extend_a_restored_group() {
        let saved = include_str!("../../../golden/expressionargs/touching.json");
        let file = parse_file(saved, "touching").unwrap();
        let case = &file.cases[2];
        assert!(restored_contacts(case, 2, 4));
        for other in ["Q", "h", "t_{4}"] {
            let mut wrong = case.clone();
            let line = wrong.snapshots[4].remove("f").unwrap();
            wrong.snapshots[4].insert(other.into(), line);
            assert!(validate_case(&wrong).is_err());
        }
        let mut missing = case.clone();
        missing.snapshots[4].remove("Z");
        assert!(validate_case(&missing).is_err());
        let mut extra = case.clone();
        let line = extra.snapshots[4]["f"].clone();
        extra.snapshots[4].insert("g".into(), line);
        assert!(validate_case(&extra).is_err());
        let mut wrong_kind = case.clone();
        let point = wrong_kind.snapshots[4]["A"].clone();
        wrong_kind.snapshots[4].insert("f".into(), point);
        assert!(validate_case(&wrong_kind).is_err());
    }

    #[test]
    fn replacing_a_tangent_drops_exactly_its_sibling_and_the_siblings_readers() {
        let script = [
            "g = Tangent(P, c)",
            "R = Reflect(Q, g_1)",
            "S = Reflect(Q, Element({g_2}, 1))",
            "T = Midpoint(Q, S)",
            "U = \"g_2\"",
        ]
        .map(str::to_string);
        let before = BTreeSet::from(["g_{1}", "g_{2}", "R", "S", "T", "U"].map(str::to_string));
        let good = BTreeSet::from(["g_{1}", "R", "U"].map(str::to_string));
        let accepts = |after: &BTreeSet<String>| {
            replaced_tangent(&script, "g_1 = Line(O, Q)", &before, after)
        };
        assert!(accepts(&good));
        for label in &before {
            let mut wrong = good.clone();
            if !wrong.remove(label) {
                wrong.insert(label.clone());
            }
            assert!(!accepts(&wrong));
        }
    }

    #[test]
    fn every_snapshot_has_the_same_labels() {
        let file = r#"{"schema":1,"generator":"g","upstream_commit":null,
          "cases":[{"id":"x","group":"g","script":["A = (0, 0)","t = A"],
          "steps":[{"action":"initial"},{"action":"move","label":"A","x":1.0,"y":0.0}],
          "snapshots":[
            {"A":{"type":"point","defined":true,"x":0.0,"y":0.0},
             "t_{1}":{"type":"point","defined":true,"x":0.0,"y":0.0},
             "t_{2}":{"type":"point","defined":true,"x":0.0,"y":0.0}},
            {"A":{"type":"point","defined":true,"x":1.0,"y":0.0},
             "t_{1}":{"type":"point","defined":true,"x":1.0,"y":0.0}}]}]}"#;
        assert!(parse_file(file, "t").is_err());
        let fixed = file.replace(
            r#""t_{1}":{"type":"point","defined":true,"x":1.0,"y":0.0}}"#,
            r#""t_{1}":{"type":"point","defined":true,"x":1.0,"y":0.0},
               "t_{2}":{"type":"point","defined":true,"x":1.0,"y":0.0}}"#,
        );
        assert!(parse_file(&fixed, "t").is_ok());
    }

    #[test]
    fn conics_carry_the_fields_of_their_type() {
        let parse = |s: &str| serde_json::from_str::<Expected>(s);
        let e = parse(
            r#"{"type":"conic","defined":true,"conic_type":"single_point","matrix":[1,1,0,0,0,0],"point":[0,0]}"#,
        )
        .unwrap();
        assert_eq!(
            e.data,
            Some(ExpectedData::Conic {
                conic_type: "single_point".into(),
                matrix: [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
                parts: ConicParts::SinglePoint { point: (0.0, 0.0) },
            })
        );
        for bad in [
            // a field of another type
            r#"{"type":"conic","defined":true,"conic_type":"single_point","matrix":[1,1,0,0,0,0],"lines":[[1,0,0],[0,1,0]]}"#,
            // a short matrix
            r#"{"type":"conic","defined":true,"conic_type":"empty","matrix":[1,1,0,0,0]}"#,
            // an unknown type
            r#"{"type":"conic","defined":true,"conic_type":"line","matrix":[1,1,0,0,0,0]}"#,
            // no type
            r#"{"type":"conic","defined":true,"matrix":[1,1,0,0,0,0]}"#,
            // fields on an undefined conic
            r#"{"type":"conic","defined":false,"conic_type":"empty"}"#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let lines = parse(
            r#"{"type":"conic","defined":true,"conic_type":"double_line","matrix":[0,1,-1,0,0,0],"lines":[[0,1,-1],[0,1,-1]]}"#,
        )
        .unwrap();
        assert!(matches!(
            lines.data,
            Some(ExpectedData::Conic {
                parts: ConicParts::Lines { .. },
                ..
            })
        ));
    }
}
