// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoInputBox.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawInputBox.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/LaTeXTextRenderer.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/ScriptType.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Controls carried by an imported construction. The kernel keeps script
//! text as data; the application decides whether a script runs.

use crate::algo::path::PathDef;
use crate::algo::vector::VectorDef;
use crate::{Construction, Def, Id, Kind};

#[path = "control/formula.rs"]
mod formula;
pub use formula::editor_state;
#[path = "control/label.rs"]
mod label;
pub(crate) use label::write_decimal;
pub use label::{latex_caption, resolve_label_mode, NumberRounding, SliderLabel};

/// The XML name of GeoGebra's scripting language of commands
/// (`ScriptType.GGBSCRIPT`). JavaScript scripts are kept, never run.
pub const GGBSCRIPT: &str = "ggbscript";
/// The events a saved file names for a script (`EventType.CLICK`,
/// `EventType.UPDATE`, `EventType.DRAG_END` and the change of a list).
pub const CLICK: &str = "click";
pub const UPDATE: &str = "update";
pub const DRAG_END: &str = "dragEnd";
pub const CHANGE: &str = "change";

/// The field of a symbolic input box around a formula of `text_height`
/// pixels, in the middle of the field of a plain box and inside the view
/// (`LaTeXTextRenderer.measureBounds`, `DrawInputBox.keepBoxOffscreen`). It
/// is painted and hit 4 pixels less wide and high.
pub fn formula_field(
    [left, top, width, height]: [f64; 4],
    text_height: f64,
    multiplier: f64,
    view_height: f64,
) -> [f64; 4] {
    let tall = (text_height + 8.0).max((30.0 * multiplier).round() + 15.0);
    let mut y = (top + (height - tall) / 2.0).trunc();
    if top > 0.0 && top < view_height {
        y = y.min(view_height - tall).max(0.0);
    }
    [left, y, width - 4.0, tall - 4.0]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Control {
    pub caption: String,
    pub scripts: Vec<ControlScript>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ControlScript {
    pub language: String,
    pub event: String,
    pub text: String,
}

impl Construction {
    pub fn control(&self, id: Id) -> Option<&Control> {
        let index = self
            .controls
            .binary_search_by_key(&id, |(id, _)| *id)
            .ok()?;
        Some(&self.controls[index].1)
    }

    /// Imported object scripts, including those attached to controls.
    pub fn object_scripts(&self, label: &str) -> &[ControlScript] {
        if let Some(scripts) = self.object_scripts.get(label) {
            return scripts;
        }
        self.id(label)
            .and_then(|id| self.control(id))
            .map_or(&[], |control| &control.scripts)
    }

    /// The GGB script of the object for an event (`GeoElement.getScript`);
    /// `event` is `click` or `update`. Scripts in other languages are not
    /// returned: the kernel never runs JavaScript.
    pub fn ggbscript(&self, label: &str, event: &str) -> Option<&ControlScript> {
        self.object_scripts(label)
            .iter()
            .find(|script| script.language == GGBSCRIPT && script.event == event)
    }

    /// The GGB scripts of all objects, as [`Self::object_scripts`] gives them.
    pub fn ggbscripts(&self) -> impl Iterator<Item = &ControlScript> {
        let own = self.controls.iter().filter(move |(id, control)| {
            !control.scripts.is_empty() && !self.object_scripts.contains_key(self.label(*id))
        });
        let scripts = self.object_scripts.values().flatten();
        let scripts = scripts.chain(own.flat_map(|(_, control)| &control.scripts));
        scripts.filter(|script| script.language == GGBSCRIPT)
    }

    /// Whether any object of the construction carries a GGB script.
    pub fn has_ggbscripts(&self) -> bool {
        self.ggbscripts().next().is_some()
    }

    /// Makes `scripts` the scripts of the object `label`: they shadow the
    /// scripts of its definition (`GeoElement.setScript` for each event).
    /// The object must exist.
    pub fn set_object_scripts(
        &mut self,
        label: &str,
        scripts: Vec<ControlScript>,
    ) -> Result<(), String> {
        if self.id(label).is_none() {
            return Err(format!("unknown object `{label}`"));
        }
        self.object_scripts.insert(label.to_owned(), scripts);
        Ok(())
    }

    /// Changes a free checkbox and updates its mathematical dependents.
    pub fn set_boolean(&mut self, id: Id, value: bool) -> Result<usize, crate::kernel::Error> {
        self.reset_replay_flags();
        let def = self
            .defs
            .get_mut(id.index())
            .ok_or(crate::kernel::Error::UnknownObject)?;
        let Def::Boolean(old) = def else {
            return Err(crate::kernel::Error::NotFree(self.label(id).to_owned()));
        };
        let changed = *old != value;
        *old = value;
        // `GeoBoolean.setValue` (112919f) calls `setDefinition(null)` before
        // it stores the value, so a set to the value the Boolean already has
        // still drops the typed literal: the file then has the element
        // without its `<expression>`. The retained line is that definition
        // here, as the exact decimal is for a free number
        // (`GeoNumeric.setValue`).
        if self.has_boolean_literal(id) {
            self.retain_file_definition(id, "");
        }
        if !changed {
            // The reference updates the cascade of the checkbox anyway.
            return Ok(self.recompute_armed(std::slice::from_ref(&id)).unwrap_or(0));
        }
        self.values[id.index()] = crate::Value::Bool(value);
        Ok(self.propagate(id))
    }

    /// Whether the free Boolean `id` still has the literal it was typed as
    /// (`k = false`): `GeoElement.getDefinition` of an independent
    /// `GeoBoolean`, which the file saves as `<expression exp="false"/>`
    /// before the element. The line retained when the object was made or
    /// defined again says so; [`Self::set_boolean`] forgets it, and a check
    /// box (`$checkBox`) never has one.
    pub fn has_boolean_literal(&self, id: Id) -> bool {
        matches!(self.defs.get(id.index()), Some(Def::Boolean(_)))
            && self.file_definition(id).is_some_and(|line| {
                line.split_once('=')
                    .is_some_and(|(_, rhs)| matches!(rhs.trim(), "true" | "false"))
            })
    }
}

// Encode arbitrary captions and inert script text as single-line fields.
pub fn encode_text(text: &str) -> String {
    encode_bytes(text.as_bytes())
}

pub(crate) fn encode_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut encoded = String::with_capacity(1 + 2 * bytes.len());
    encoded.push('_');
    for byte in bytes {
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

pub fn decode_text(encoded: &str) -> Result<String, String> {
    String::from_utf8(decode_bytes(encoded)?).map_err(|_| "invalid control text".into())
}

pub(crate) fn decode_bytes(encoded: &str) -> Result<Vec<u8>, String> {
    let encoded = encoded.strip_prefix('_').ok_or("invalid control text")?;
    if !encoded.is_ascii() || !encoded.len().is_multiple_of(2) {
        return Err("invalid control text".into());
    }
    (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "invalid control text".into())
}

/// Uses a named boolean directly or adds an anonymous boolean expression.
pub fn visibility_boolean(c: &mut Construction, owner: &str, source: &str) -> Result<Id, String> {
    if let Some(id) = c.id(source) {
        return (c.kind(id) == Kind::Boolean)
            .then_some(id)
            .ok_or_else(|| format!("`{source}` is not a boolean"));
    }
    let mut label = format!("\0condition:{owner}");
    if c.id(&label).is_some() {
        label = format!("{label}:{}", c.len());
    }
    if crate::expr::argument_object(c, source, &label, Kind::Boolean) {
        Ok(c.id(&label).expect("the boolean was just added"))
    } else {
        Err("the visibility expression cannot be evaluated as a boolean".into())
    }
}

pub(crate) fn define(
    c: &mut Construction,
    label: &str,
    form: &str,
    args: &[&str],
) -> Result<Id, String> {
    let (def, caption, scripts) = match (form, args) {
        ("$button", [caption, scripts @ ..]) => (Def::Button, caption, scripts),
        ("$checkBox", [value, caption, scripts @ ..]) => (
            Def::Boolean(value.parse().map_err(|_| "invalid checkbox value")?),
            caption,
            scripts,
        ),
        ("$inputBox", [linked, caption, scripts @ ..]) => {
            let linked = if linked.is_empty() {
                None
            } else {
                Some(crate::script::object(c, linked)?)
            };
            (Def::InputBox(linked), caption, scripts)
        }
        _ => return Err("invalid control definition".into()),
    };
    let caption = decode_text(caption)?;
    let scripts = decode_scripts(scripts)?;
    let id = c.add(label, def).map_err(|e| e.to_string())?;
    c.controls.push((id, Control { caption, scripts }));
    Ok(id)
}

pub fn decode_scripts(fields: &[&str]) -> Result<Vec<ControlScript>, String> {
    let (scripts, []) = fields.as_chunks::<3>() else {
        return Err("invalid object script fields".into());
    };
    scripts
        .iter()
        .map(|&[language, event, text]| {
            Ok(ControlScript {
                language: decode_text(language)?,
                event: decode_text(event)?,
                text: decode_text(text)?,
            })
        })
        .collect()
}

pub fn encode_scripts(scripts: &[ControlScript]) -> impl Iterator<Item = String> + '_ {
    scripts.iter().flat_map(|script| {
        [&script.language, &script.event, &script.text].map(|field| encode_text(field))
    })
}

type Position = (f64, f64);

/// The drawable properties of a numeric slider.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderStyle {
    pub position: Option<Position>,
    pub absolute: bool,
    pub horizontal: bool,
    pub width: f64,
    pub fixed: bool,
    pub knob_size: Option<f64>,
    pub step: Option<f64>,
    pub step_expression: Option<std::sync::Arc<str>>,
}

impl SliderStyle {
    pub(crate) const DEFAULT: Self = Self {
        position: None,
        absolute: true,
        horizontal: true,
        width: 200.0,
        fixed: false,
        knob_size: None,
        step: None,
        step_expression: None,
    };
}

static DEFAULT_SLIDER_STYLE: SliderStyle = SliderStyle::DEFAULT;

impl Default for SliderStyle {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The drawable properties of a checkbox.
///
/// `fixed` is the lock of its place on the canvas (`GeoBoolean.checkboxFixed`),
/// which every Boolean value has, also one with a definition. It is not the
/// lock of the object (`GeoElement.setFixed`), which keeps its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckboxStyle {
    pub position: Option<[i32; 2]>,
    pub fixed: bool,
}

impl CheckboxStyle {
    /// The constructor of `GeoBoolean` sets `checkboxFixed = true` and gives
    /// no place: a new Boolean value is locked before and after its place is
    /// set. Only a style that says so frees it (`$checkboxStyle`, the lock
    /// row, or a file with `<checkbox fixed="false"/>`).
    pub(crate) const DEFAULT: Self = Self {
        position: None,
        fixed: true,
    };
}

impl Default for CheckboxStyle {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Saved canvas placement and length of an input box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputBoxStyle {
    /// Created by a bare textfield element. Even a Textfield command
    /// with no input is a dependent GeoInputBox in Desktop.
    pub independent: bool,
    pub position: [i32; 2],
    pub length: i32,
}

impl Default for InputBoxStyle {
    fn default() -> Self {
        Self {
            independent: false,
            position: [30, 30],
            length: 20,
        }
    }
}

pub const MAX_INPUT_BOX_CHARS: usize = 256;

/// The characters a dialog takes for the caption of a button.
pub const MAX_BUTTON_CHARS: usize = 128;
/// The size of a caption in pixels.
pub const BUTTON_FONT_SIZE: f32 = 12.0;

/// The width of the caption of a button, which breaks no lines.
pub fn button_text_width(text: &str, size: f32, face: geo_latex::Face) -> f64 {
    text.lines()
        .map(|line| f64::from(geo_latex::plain_width(line, size, face)))
        .sum()
}

/// `DrawButtonWidget.preparePaint`: the width and height of a button around
/// its caption (the width, and the height of the font or of the formula) and
/// its picture.
pub fn button_size(text: Option<[f64; 2]>, picture: Option<[f64; 2]>) -> [f64; 2] {
    let gap = if text.is_some() && picture.is_some() {
        4.0
    } else {
        0.0
    };
    let [text_width, text_height] = text.unwrap_or_default();
    let [image_width, image_height] = picture.unwrap_or_default();
    let width = (text_width + 20.0).trunc().max(image_width + 20.0);
    let height = if text_height.trunc() == 24.0 && picture.is_none() {
        36.0
    } else {
        (text_height + image_height + gap + 11.0).trunc()
    };
    [width, height].map(|side| side.max(24.0))
}

pub fn bounded_input_box_text(text: &str) -> &str {
    text.char_indices()
        .nth(MAX_INPUT_BOX_CHARS)
        .map_or(text, |(at, _)| &text[..at])
}

impl Construction {
    pub(crate) fn set_input_box_style(&mut self, id: Id, style: InputBoxStyle) {
        self.input_box_styles.insert(id, style);
    }

    pub fn input_box_style(&self, id: Id) -> InputBoxStyle {
        self.input_box_styles.get(&id).copied().unwrap_or_default()
    }

    /// Assigning the same expression again creates a fresh placement
    /// for an anonymous path point or a conditional list selection.
    pub fn has_path_placement(&self, id: Id) -> bool {
        self.anchor_paths.get(&id).is_some()
    }

    /// Sources that retain a symbolic result when a point is deleted.
    pub fn step_derivative_sources(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        self.anchor_paths
            .get(&id)
            .into_iter()
            .flat_map(|p| p.derivative_sources())
    }

    /// Undo reads XML after the inputs have their restored values.
    /// A replayed journal may have evaluated Point(path) before the
    /// last move. Rebind the points and the types of Element branches.
    pub fn reload_anonymous_placements(&mut self) {
        crate::expr::point_anchor::Placements::reload(self);
    }

    /// Capture placement when an expression is attached or read from XML.
    /// Editing another property does not reposition the point.
    pub(crate) fn remember_anchor_paths(&mut self, id: Id) {
        let (class, tag) = match self.kind(id) {
            Kind::Vector => ("vector", "startPoint"),
            Kind::List => ("list", "startPoint"),
            Kind::Point => ("point", "incrementY"),
            _ => return,
        };
        let paths = {
            let attr = self.placement_attributes(id, class, tag);
            let increment = tag == "incrementY";
            let name = if increment {
                attr("val")
            } else {
                attr("exp").or_else(|| attr("label"))
            };
            if name.is_some_and(|s| self.anchor_paths.get(&id).is_some_and(|old| old.matches(s))) {
                return;
            }
            name.and_then(|s| crate::expr::point_anchor::SavedPaths::new(self, s, increment))
        };
        if let Some(saved) = &paths {
            saved.commit_derivatives(self);
        }
        self.anchor_paths.assign(id, paths);
    }

    /// Read the point's live vertical increment. An expression evaluated
    /// without its owner instead places any anonymous points afresh.
    pub fn vertical_increment(&self, id: Id, source: &str) -> Option<f64> {
        if let Some(paths) = self
            .anchor_paths
            .get(&id)
            .filter(|p| self.kind(id) == Kind::Point && p.matches(source))
        {
            return match paths.value(self, id)? {
                crate::Value::Number(n) => Some(n),
                _ => None,
            };
        }
        crate::expr::point_increment_value(self, source)
    }

    /// Resolve the tag of a particular object, including any unlabelled
    /// path points created when its start point was assigned.
    pub fn resolve_object_start_point<'a>(
        &self,
        id: Id,
        attr: impl Fn(&str) -> Option<&'a str>,
    ) -> Option<Option<[f64; 3]>> {
        if let Some(paths) = self.anchor_paths.get(&id) {
            if attr("exp")
                .or_else(|| attr("label"))
                .is_some_and(|s| paths.matches(s) && self.id(s).is_none())
            {
                return Some(match paths.value(self, id)? {
                    crate::Value::Point { x, y } => Some([x, y, 1.]),
                    _ => None,
                });
            }
        }
        self.resolve_start_point(attr)
    }

    /// Resolve a saved homogeneous anchor, distinguishing an undefined point
    /// from a missing tag. An expression can refer to live construction objects.
    pub fn resolve_start_point<'a>(
        &self,
        attr: impl Fn(&str) -> Option<&'a str>,
    ) -> Option<Option<[f64; 3]>> {
        let c = self;
        if let Some(name) = attr("exp").or_else(|| attr("label")) {
            let value = match c.id(name) {
                Some(point) => c.value(point),
                None => crate::expr::arithmetic_point_value(c, name)?,
            };
            return Some(match value {
                crate::Value::Point { x, y } => Some([x, y, 1.0]),
                _ => None,
            });
        }
        let number = |key| attr(key).and_then(|v| v.trim().parse::<f64>().ok());
        let [x, y] = [number("x"), number("y")];
        if x.is_none() && y.is_none() {
            return None;
        }
        Some(Some([
            x.unwrap_or(f64::NAN),
            y.unwrap_or(f64::NAN),
            number("z").unwrap_or(1.0),
        ]))
    }

    /// The edited tag replaces the complete saved tag, including when
    /// the editor removes a start point.
    pub(crate) fn placement_attributes<'a>(
        &'a self,
        id: Id,
        class: &str,
        tag_name: &str,
    ) -> impl Fn(&str) -> Option<&'a str> + 'a {
        let style = self.appearance(id);
        let edit = style.file_tags.get(tag_name);
        let saved = style
            .saved_tags
            .as_ref()
            .filter(|tags| tags.class == class)
            .and_then(|tags| tags.tags.iter().rev().find(|tag| tag.name == tag_name));
        move |key: &str| {
            if let Some(attrs) = edit {
                attrs
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str())
            } else {
                saved?
                    .attributes
                    .iter()
                    .find(|[k, _]| k == key)
                    .map(|[_, v]| v.as_str())
            }
        }
    }

    /// The outer option distinguishes a missing anchor from a temporarily
    /// undefined point. Only a missing anchor falls back to the definition.
    pub fn vector_anchor(&self, id: Id) -> Option<Option<(f64, f64)>> {
        if self.kind(id) != Kind::Vector || self.start_point_is_replaced(id) {
            return None;
        }
        let point = self.resolve_object_start_point(
            id,
            self.placement_attributes(id, "vector", "startPoint"),
        )?;
        Some(point.and_then(|[x, y, z]| {
            let start = if z == 0.0 { (0.0, 0.0) } else { (x / z, y / z) };
            (start.0.is_finite() && start.1.is_finite()).then_some(start)
        }))
    }

    /// Widget start points take precedence over legacy pixel offsets.
    pub fn widget_anchor(&self, id: Id) -> Option<(bool, (f64, f64))> {
        let class = match self.kind(id) {
            Kind::Button => "button",
            Kind::InputBox => "textfield",
            _ => return None,
        };
        let attr = self.placement_attributes(id, class, "startPoint");
        let [x, y, z] = self.resolve_start_point(&attr)?.unwrap_or([f64::NAN; 3]);
        Some(if attr("absolute") == Some("true") {
            (true, (f64::from((x / z) as i32), f64::from((y / z) as i32)))
        } else {
            (false, (x / z, y / z))
        })
    }

    /// Coordinate and extent of the editor in canvas pixels.
    pub fn input_box_rect(&self, id: Id) -> [f64; 4] {
        let style = self.input_box_style(id);
        let [x, y] = style.position.map(f64::from);
        let width = (16.0 * 0.81 * f64::from(style.length.max(1))).round();
        let label_width =
            geo_latex::plain_width(self.input_box_caption(id), 16.0, geo_latex::Face::default());
        [x + f64::from(label_width) + 2.0, y, width, 30.0]
    }

    pub fn input_box_caption(&self, id: Id) -> &str {
        if !self.drawing_style(id).show_label {
            return "";
        }
        let caption = self
            .appearance(id)
            .caption
            .as_deref()
            .or_else(|| self.control(id).map(|control| control.caption.as_str()))
            .filter(|caption| !caption.is_empty())
            .unwrap_or_else(|| self.label(id));
        bounded_input_box_text(caption)
    }

    /// What a button shows: its caption, else its name.
    pub fn button_caption(&self, id: Id) -> &str {
        self.appearance(id)
            .caption
            .as_deref()
            .or_else(|| self.control(id).map(|control| control.caption.as_str()))
            .filter(|caption| !caption.trim().is_empty())
            .unwrap_or_else(|| self.label(id))
    }

    /// The place of a button in canvas pixels: its label offset
    /// (`GeoButton.getScreenLocX`) and the size of its caption.
    pub fn button_rect(&self, id: Id) -> [f64; 4] {
        let [x, y] = self
            .appearance(id)
            .label_offset
            .map(Option::unwrap_or_default);
        let face = geo_latex::Face::default();
        let width = button_text_width(self.button_caption(id), BUTTON_FONT_SIZE, face);
        let [width, height] = button_size(Some([width, BUTTON_FONT_SIZE.into()]), None);
        [f64::from(x), f64::from(y), width, height]
    }

    /// `processLinkedGeoList`: links an input box without a link to the
    /// object an older file names once the whole construction is read. The
    /// box keeps its place in the construction order and stays free, so a
    /// file saved from it holds no link (`GeoInputBox` writes none).
    pub fn link_input_box(&mut self, id: Id, linked: Id) -> Result<(), String> {
        if !matches!(self.defs.get(id.index()), Some(Def::InputBox(None))) {
            return Err(format!(
                "`{}` is no input box without a link",
                self.label(id)
            ));
        }
        if linked == id || linked.index() >= self.len() {
            return Err("an input box cannot link to this object".into());
        }
        self.late_input_links.insert(id, linked);
        Ok(())
    }

    /// The object an input box edits: the one it was made with, or the one
    /// an older file linked it to later.
    pub fn input_box_link(&self, id: Id) -> Option<Id> {
        match self.defs.get(id.index())? {
            Def::InputBox(Some(link)) => Some(*link),
            Def::InputBox(None) => self.late_input_links.get(&id).copied(),
            _ => None,
        }
    }

    pub fn editable_input_box_link(&self, id: Id) -> Option<Id> {
        let link = self.input_box_link(id)?;
        let editable = matches!(
            self.kind(link),
            Kind::Number
                | Kind::Angle
                | Kind::Boolean
                | Kind::Text
                | Kind::Point
                | Kind::Vector
                | Kind::Function
                | Kind::FunctionNVar
                | Kind::Line
                | Kind::List
                | Kind::Conic
                | Kind::Circle
                | Kind::ImplicitCurve
        );
        editable.then_some(link)
    }

    /// Whether an input box takes no text with these names. Its parser knows
    /// no command but `If` (`FunctionParser.makeFunctionNode`) and objects
    /// of one letter only, with an index in braces or primes
    /// (`Variable.acceptLabelInputbox`). The symbolic editor writes the
    /// braces of an index itself: `index` accepts it without them.
    pub fn input_box_refuses(&self, source: &str, index: bool) -> bool {
        use crate::expr::{lex, names, two_number_command};
        // `addInputBoxExcludedFunctions`; `asin` and the like are read as
        // the inverse functions all the same.
        let function = |name: &str| {
            names::is_builtin(name)
                && (two_number_command(name).is_none() || matches!(name, "nCr" | "nPr"))
                && !matches!(
                    name,
                    "cosec"
                        | "cosech"
                        | "cotan"
                        | "cotanh"
                        | "ld"
                        | "lg"
                        | "log2"
                        | "log10"
                        | "real"
                        | "imaginary"
                )
        };
        let Ok(tokens) = lex::tokens(source) else {
            return true;
        };
        tokens.iter().any(|token| {
            let lex::Tok::Name { call, .. } = token.tok else {
                return false;
            };
            let name = &source[token.start..token.end];
            if self.resolve_label(name).is_some() {
                let mut rest = name.chars();
                rest.next();
                let rest = rest.as_str().trim_start_matches('\'');
                return !(rest.is_empty()
                    || rest.starts_with("_{") && rest.ends_with('}')
                    || index && rest.starts_with('_'));
            }
            let known = |name: &str| self.resolve_label(name).is_some();
            call && !name.eq_ignore_ascii_case("If")
                && !function(name)
                // `f'(3)` and the product `b sin(1)` written `bsin(1)`
                && !known(name.trim_end_matches('\''))
                && !name.char_indices().skip(1).any(|(at, _)| {
                    let (letters, last) = name.split_at(at);
                    function(last) && letters.char_indices().all(|(at, letter)| {
                        known(&letters[at..at + letter.len_utf8()])
                    })
                })
        })
    }

    /// The number a text without objects and commands gives an input box.
    pub fn input_box_number(&self, source: &str) -> Option<f64> {
        crate::expr::independent_number(self, source)
    }

    /// Symbolic input edits keep the type of the linked object.
    pub fn with_input_box_replacement<T>(
        &mut self,
        field: Id,
        edit: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.input_box_replacement.replace(field);
        let result = edit(self);
        self.input_box_replacement = previous;
        result
    }

    /// The input boxes linked after they were made, with their objects.
    pub fn late_input_links(&self) -> impl Iterator<Item = (Id, Id)> + '_ {
        self.late_input_links
            .iter()
            .map(|(&id, &linked)| (id, linked))
    }

    /// The preview used by the canvas, algebra panel and SVG.
    pub fn input_box_text(&self, id: Id) -> std::borrow::Cow<'_, str> {
        if let Some(link) = self.input_box_link(id).filter(|_| !self.symbolic_mode(id)) {
            if let Some(rounded) = self.input_box_rounded_number(id, link) {
                return rounded.into();
            }
            if let (Def::FreePoint { .. }, crate::Value::Point { x, y }) =
                (self.def(link), self.value(link))
            {
                if self.construction_source(link).is_none() && self.coordinate_mode(link).is_none()
                {
                    // `InputBoxRenderer` uses the edit template for point values.
                    let rounding = self.number_rounding().for_editing();
                    return format!("({}, {})", rounding.text(x), rounding.text(y)).into();
                }
            }
        }
        match self.input_box_edit_text(id) {
            std::borrow::Cow::Borrowed(text) => bounded_input_box_text(text).into(),
            std::borrow::Cow::Owned(mut text) => {
                text.truncate(bounded_input_box_text(&text).len());
                text.into()
            }
        }
    }

    /// The complete text shown when starting an edit.
    pub fn input_box_edit_text(&self, id: Id) -> std::borrow::Cow<'_, str> {
        if let Some(link) = self.input_box_link(id) {
            if let Some(rounded) = self.input_box_rounded_number(id, link) {
                return rounded.into();
            }
        }
        self.input_box_value_text(id)
    }

    /// The submitted text kept by GeoInputBox when its linked object is undefined.
    pub fn input_box_temporary_text(&self, id: Id) -> Option<&str> {
        let link = self.input_box_link(id)?;
        if self.value(link).is_defined() {
            return None;
        }
        self.appearance(id)
            .saved_tags
            .as_ref()?
            .tags
            .iter()
            .find(|tag| tag.name == "tempUserInput")?
            .attributes
            .iter()
            .find_map(|[name, text]| (name == "eval").then_some(text.as_str()))
    }

    /// Whether `set_undefined_until_computed` emptied `id`, whose definition
    /// still has a text.
    fn is_emptied(&self, id: Id) -> bool {
        let emptied = match self.kind(id) {
            Kind::Line | Kind::Conic | Kind::Circle | Kind::ImplicitCurve => true,
            _ => self.is_boolean_function(id),
        };
        emptied && !self.value(id).is_defined() && self.reads(id).is_empty()
    }

    /// The formula that `LaTeX(box)` gives and a symbolic box shows at rest
    /// (`InputBoxRenderer.getText`).
    pub fn input_box_latex(&self, id: Id) -> String {
        let Some(link) = self.input_box_link(id) else {
            return formula::text_formula("");
        };
        if let Some(input) = self.input_box_temporary_text(id) {
            return input.to_owned();
        }
        let kind = self.kind(link);
        if kind == Kind::Text {
            return formula::text_formula(self.text(link).unwrap_or_default());
        }
        if self.is_emptied(link) {
            return String::new();
        }
        let def = self.def(link);
        let on_path = matches!(
            def,
            Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
        );
        let edited = match kind {
            Kind::Point | Kind::Vector
                if !on_path
                    && self.coordinate_mode(link)
                        != Some(crate::algo::point::CoordMode::Complex) =>
            {
                Some(self.input_box_value_text(id))
                    .filter(|text| self.is_coordinate_text(kind, text))
            }
            Kind::List if self.has_list_editor(link) => Some(self.input_box_value_text(id)),
            _ => None,
        };
        if let Some(text) = edited {
            return formula::editor_formula(&text, kind == Kind::Vector);
        }
        let rounding = self
            .appearance(id)
            .input_rounding
            .unwrap_or(NumberRounding::Decimals(15));
        let value = on_path || kind == Kind::Boolean && self.reads(link).is_empty();
        self.input_box_formula(link, value, rounding)
            .filter(|text| text != "?")
            .unwrap_or_default()
    }

    /// The input boxes of `link` that keep a wrong text.
    pub fn input_box_drafts(&self, link: Id) -> Vec<Id> {
        let kept = |id: &Id| {
            let tags = self.appearance(*id).saved_tags.as_ref();
            self.input_box_link(*id) == Some(link)
                && tags.is_some_and(|tags| tags.tags.iter().any(|tag| tag.name == "tempUserInput"))
        };
        self.ids().filter(kept).collect()
    }

    /// The journal and the file use the same representation for a failed edit.
    pub(crate) fn set_input_box_draft(
        &mut self,
        id: Id,
        input: Option<&str>,
    ) -> Result<(), String> {
        use crate::kernel::appearance::{SavedTag, SavedTags};
        if input.is_some_and(|text| text.char_indices().nth(16_384).is_some()) {
            return Err("the input box entry exceeds 16,384 characters".into());
        }
        self.input_box_link(id)
            .ok_or("the input box has no linked object")?;
        let mut style = self.appearance(id).clone();
        if let Some(tags) = &mut style.saved_tags {
            tags.tags.retain(|tag| tag.name != "tempUserInput");
        }
        if let Some(input) = input {
            let input = input.replace("{?}", "{}");
            let tags = style.saved_tags.get_or_insert_with(|| SavedTags {
                class: "textfield".into(),
                tags: Vec::new(),
            });
            tags.tags.push(SavedTag {
                name: "tempUserInput".into(),
                attributes: vec![["eval".into(), input.clone()], ["display".into(), input]],
                children: Vec::new(),
            });
        }
        self.set_appearance(id, style)?;
        self.propagate(id);
        Ok(())
    }

    /// The complete linked value, for editing and comparison.
    pub fn input_box_value_text(&self, id: Id) -> std::borrow::Cow<'_, str> {
        let Some(link) = self.input_box_link(id) else {
            return "".into();
        };
        if let Some(input) = self.input_box_temporary_text(id) {
            return input.into();
        }
        let kind = self.kind(link);
        if kind == Kind::Text {
            return self.text(link).unwrap_or_default().into();
        }
        let symbolic = self.symbolic_mode(id);
        if self.is_emptied(link) {
            return "".into();
        }
        let def = self.def(link);
        let on_path = matches!(
            def,
            Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
        );
        let coordinates = matches!(
            def,
            Def::FreePoint { .. } | Def::Vector(VectorDef::Free { .. })
        );
        let value_only = on_path
            // `GeoBoolean.set` takes no definition
            || kind == Kind::Boolean && self.reads(link).is_empty()
            || self.is_free_scalar(link)
                && (kind == Kind::Number && !symbolic || self.construction_source(link).is_none())
            || coordinates
                && self.coordinate_mode(link).is_none()
                && self.construction_source(link).is_none();
        if !value_only {
            let rounding = self.appearance(id).input_rounding.unwrap_or_else(|| {
                if !symbolic && kind.is_number() {
                    self.number_rounding()
                } else {
                    NumberRounding::Decimals(15)
                }
            });
            if let Some(text) = self.input_box_definition(link, symbolic, rounding) {
                // the undefined forms a wrong text leaves
                let undefined = ["?", "?°", "If(false, {})"];
                let complex =
                    self.coordinate_mode(link) == Some(crate::algo::point::CoordMode::Complex);
                return if undefined.contains(&&*text) || complex && text == "(?, ?)" {
                    String::new()
                } else {
                    text
                }
                .into();
            }
        }
        let pair = |x: String, y: String| {
            if symbolic && kind == Kind::Vector {
                format!("{{{{{x}}}, {{{y}}}}}")
            } else {
                // `GeoPoint.toValueString` in the editor's template
                let space = if symbolic && on_path { "" } else { " " };
                format!("({x},{space}{y})")
            }
        };
        match self.value(link) {
            crate::Value::Number(n) if kind == Kind::Angle => {
                let degrees = n.to_degrees();
                if symbolic {
                    // without the noise of the conversion from radians
                    let text = NumberRounding::SignificantFigures(15).text(degrees);
                    format!("{}°", text.parse().unwrap_or(degrees)).into()
                } else {
                    format!("{}°", self.format_display_number(degrees)).into()
                }
            }
            crate::Value::Number(n) => n.to_string().into(),
            crate::Value::Bool(b) => if b { "true" } else { "false" }.into(),
            crate::Value::Point { x, y } if on_path => {
                let rounding = self.number_rounding().for_editing();
                pair(rounding.text(x), rounding.text(y)).into()
            }
            crate::Value::Point { x, y } | crate::Value::Vector { x, y } => {
                pair(x.to_string(), y.to_string()).into()
            }
            crate::Value::Undefined if coordinates => pair("?".into(), "?".into()).into(),
            crate::Value::Undefined | crate::Value::InputBox => "".into(),
            _ => self.construction_source(link).unwrap_or_default().into(),
        }
    }
}

/// Slider geometry in canvas pixels, shared by picking, painting and SVG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderGeometry {
    pub start: Position,
    pub end: Position,
    pub knob: Position,
    pub radius: f64,
    pub horizontal: bool,
}

pub const CHECKBOX_SIZE: f64 = 26.0;
pub const CHECKBOX_INSET: f64 = 5.0;
pub const CHECKBOX_HIT_SIZE: f64 = CHECKBOX_SIZE + 12.0;

impl SliderGeometry {
    /// Pointer distance and track length in the same screen units.
    pub fn pointer(self, at: Position) -> (f64, f64) {
        let (offset, length) = if self.horizontal {
            (at.0 - self.start.0, self.end.0 - self.start.0)
        } else {
            (self.start.1 - at.1, self.start.1 - self.end.1)
        };
        (offset * length.signum(), length.abs())
    }

    /// Label anchor at the knob, with room for the handle's outline.
    pub fn label_anchor(&self) -> Position {
        if self.horizontal {
            (
                (self.knob.0 - 9.0).max(0.0),
                self.knob.1 - self.radius - 5.0,
            )
        } else {
            (self.knob.0 + self.radius + 5.0, self.knob.1 + self.radius)
        }
    }
}

impl Construction {
    pub fn set_slider_style(&mut self, id: Id, style: SliderStyle) {
        if self.slider_style(id).step != style.step
            || self.slider_style(id).step_expression != style.step_expression
        {
            if let Some(source) = style.step_expression.as_deref() {
                self.keep_slider_inputs(source);
            }
            let automatic = self.automatic_option(id);
            if let Some(animation) = self.animations.get_mut(&id) {
                animation.auto_step =
                    automatic || (style.step.is_none() && style.step_expression.is_none());
                if let Some(step) = style.step {
                    animation.step = step;
                }
            }
        }
        self.slider_styles.insert(id, style);
    }

    /// A deliberate increment edit also replaces the step in the command's
    /// animation options. Restoring older slider layouts keeps their precedence.
    pub(crate) fn set_slider_increment(&mut self, id: Id, step: Option<f64>) {
        self.forget_detached_step(id);
        // setAutoStep does not replace the previous value. The panel
        // distinguishes an anonymous constant from a named or dependent
        // increment on an angle even when no step is written to XML.
        let prior = if step.is_none() && self.kind(id) == crate::Kind::Angle {
            self.slider_animation_options(id)[0]
                .or(self.slider_style(id).step_expression.as_deref())
                .filter(|s| !self.constant_numeric_argument(s))
                .map(str::to_owned)
        } else {
            None
        };
        let mut style = self.slider_style(id).clone();
        style.step = step;
        style.step_expression = None;
        self.set_slider_style(id, style);
        let options = self.slider_animation_options.entry(id).or_default();
        options.args[0] = step.map(|step| step.to_string()).or(prior);
        options.automatic = step.is_none();
        if step.is_some() {
            options.detached_expression = false;
        }
        if let Some(animation) = self.animations.get_mut(&id) {
            animation.auto_step = step.is_none();
            if let Some(step) = step {
                animation.step = step;
            }
        }
    }

    pub fn slider_style(&self, id: Id) -> &SliderStyle {
        self.slider_styles.get(&id).unwrap_or(&DEFAULT_SLIDER_STYLE)
    }

    /// The number of sliders installed before this one.
    pub fn slider_default_slot(&self, id: Id) -> Option<usize> {
        self.slider_default_slots.get(&id).copied()
    }

    /// The classic desktop placement in GeoNumeric.initScreenLocation.
    pub fn default_slider_position(absolute: bool, count: usize) -> Position {
        if absolute {
            // EuclidianView.MINIMUM_SAFE_AREA is applied before the y wrap.
            const INSET: usize = 8;
            let y = INSET + 50 + 40 * count;
            ((INSET + 30) as f64, (y / 400 * 10 + y % 400) as f64)
        } else {
            (-5.0, 10.0 - count as f64)
        }
    }

    pub fn slider_position(&self, id: Id, style: &SliderStyle) -> Position {
        style.position.unwrap_or_else(|| {
            let count = self.slider_default_slot(id).unwrap_or_else(|| {
                self.sliders
                    .partition_point(|&(index, ..)| index < id.index())
            });
            Self::default_slider_position(style.absolute, count)
        })
    }

    pub fn slider_geometry(
        &self,
        id: Id,
        scales: Position,
        to_screen: impl FnOnce(Position) -> Position,
    ) -> Option<SliderGeometry> {
        let crate::Value::Number(value) = self.value(id) else {
            return None;
        };
        let (min, max) = self.slider_interval(id)?;
        let style = self.slider_style(id);
        let position = self.slider_position(id, style);
        let (start, width) = if style.absolute {
            ((position.0.max(0.0), position.1.max(0.0)), style.width)
        } else {
            (
                to_screen(position),
                style.width * if style.horizontal { scales.0 } else { scales.1 },
            )
        };
        let span = max - min;
        let fraction = if span == 0.0 {
            0.0
        } else if span.is_finite() {
            (value - min) / span
        } else {
            (0.5 * value - 0.5 * min) / (0.5 * max - 0.5 * min)
        };
        let along = |distance| {
            if style.horizontal {
                (start.0 + distance, start.1)
            } else {
                (start.0, start.1 - distance)
            }
        };
        let end = along(width);
        let knob = along(width * fraction.clamp(0.0, 1.0));
        let finite = [start.0, start.1, end.0, end.1, knob.0, knob.1]
            .into_iter()
            .all(|x: f64| (x as f32).is_finite());
        finite.then_some(SliderGeometry {
            start,
            end,
            knob,
            // The desktop computes the diameter as twice an integer radius
            // plus one. Keep it representable for both painting and picking.
            radius: (style.knob_size.unwrap_or(5.0) + 0.5).clamp(0.5, f64::from(i32::MAX) / 2.0),
            horizontal: style.horizontal,
        })
    }

    /// Converts a position along the track into a min-relative increment.
    pub fn slider_pointer_value(
        &self,
        id: Id,
        (offset, track): Position,
        click: bool,
    ) -> Option<f64> {
        use super::animation::check_decimal_fraction;
        let (min, max) = self.slider_interval(id).filter(|(min, max)| min <= max)?;
        if !(offset.is_finite() && track.is_finite() && track > 0.0) {
            return None;
        }
        let offset = offset.clamp(0.0, track);
        let width = max - min;
        let angle = self.kind(id) == crate::Kind::Angle;
        let step = self.slider_step_value(id);
        if !step.is_finite() {
            return None;
        }
        // EuclidianController.getSliderValue multiplies before dividing.
        let product = offset * width;
        let distance = if product.is_finite() {
            product / track
        } else {
            (offset / track) * width
        };
        let steps = distance / step;
        let value = if !width.is_finite() {
            let fraction = offset / track;
            min * (1.0 - fraction) + max * fraction
        } else if step == 0.0 {
            // Math.round(distance / 0) * 0 is zero.
            min
        } else if steps.is_finite() {
            min + crate::expr::math::java_round(steps) as f64 * step
        } else {
            min + distance
        };
        let mut value = if step > crate::tol::MIN_PRECISION {
            check_decimal_fraction(value)
        } else {
            value
        };
        if angle {
            let degrees = 180.0 / std::f64::consts::PI;
            value = check_decimal_fraction(value * degrees) / degrees;
        }
        if click {
            let old = self.number(id)?;
            // Clicking advances one step toward the rounded target, even
            // when the current value is between two notches.
            if (value - old).abs() >= crate::tol::STANDARD_PRECISION {
                value = check_decimal_fraction(if value > old {
                    (old + step).min(max)
                } else {
                    (old - step).max(min)
                });
            }
        }
        value.is_finite().then(|| value.clamp(min, max))
    }

    pub fn set_checkbox_style(&mut self, id: Id, style: CheckboxStyle) {
        self.checkbox_styles.insert(id, style);
    }

    /// The style that was set, else that of a new `GeoBoolean`: locked.
    pub fn checkbox_style(&self, id: Id) -> CheckboxStyle {
        self.checkbox_styles.get(&id).copied().unwrap_or_default()
    }

    /// The classic desktop placement in GeoBoolean.initScreenLocation.
    pub fn checkbox_position(&self, id: Id) -> Option<Position> {
        let index = self.free_booleans.binary_search(&id).ok()?;
        let [x, y] = self.checkbox_style(id).position.unwrap_or_else(|| {
            let y = 5 + 30 * index;
            [5, (y / 400 * 10 + y % 400) as i32]
        });
        Some((f64::from(x), f64::from(y)))
    }
}

#[cfg(test)]
mod tests {
    /// `GeoBoolean.setValue` (112919f) starts with `setDefinition(null)`:
    /// the literal goes with the first set, whatever the value. A check box
    /// has no literal and keeps the line it was made from.
    #[test]
    fn a_set_boolean_forgets_its_typed_literal_even_at_the_same_value() {
        let mut c = crate::script::load("k = false\nt = true\nb = $checkBox(false, _)").unwrap();
        let [k, t, b] = ["k", "t", "b"].map(|label| c.id(label).unwrap());
        c.retain_file_definition(k, "k = false");
        c.retain_file_definition(t, "t = true");
        c.retain_file_definition(b, "b = $checkBox(false, _)");
        assert!(c.has_boolean_literal(k) && c.has_boolean_literal(t));
        assert!(!c.has_boolean_literal(b));
        // the same value: nothing is computed again, the literal is gone
        assert_eq!(c.set_boolean(k, false).unwrap(), 0);
        assert!(!c.has_boolean_literal(k));
        assert_eq!(c.file_definition(k), None);
        assert_eq!(c.value(k), crate::Value::Bool(false));
        // a second set finds nothing to forget
        assert_eq!(c.set_boolean(k, false).unwrap(), 0);
        assert!(!c.has_boolean_literal(k));
        // another value
        c.set_boolean(t, false).unwrap();
        assert!(!c.has_boolean_literal(t));
        assert_eq!(c.value(t), crate::Value::Bool(false));
        // the line of a check box is no literal and stays
        c.set_boolean(b, false).unwrap();
        assert_eq!(c.file_definition(b), Some("b = $checkBox(false, _)"));
        // a number is no Boolean, whatever line it keeps
        let n = crate::script::exec(&mut c, "n = 2").unwrap().unwrap();
        c.retain_file_definition(n, "n = true");
        assert!(!c.has_boolean_literal(n));
    }

    /// `GeoBoolean`: `checkboxFixed = true` in the constructor, for a value
    /// with a definition too, and whenever the place is set afterwards.
    #[test]
    fn a_new_boolean_value_is_locked_in_its_place_until_a_style_frees_it() {
        use super::CheckboxStyle;
        assert!(CheckboxStyle::default().fixed);
        assert_eq!(CheckboxStyle::default().position, None);
        let mut c = crate::script::load("p = true\nq = false\na = 5\nr = a > 3").unwrap();
        let [p, q, r] = ["p", "q", "r"].map(|label| c.id(label).unwrap());
        for id in [p, q, r] {
            assert!(c.checkbox_style(id).fixed);
        }
        // setting the place keeps the lock
        let placed = CheckboxStyle {
            position: Some([40, 50]),
            ..c.checkbox_style(p)
        };
        c.set_checkbox_style(p, placed);
        assert!(c.checkbox_style(p).fixed);
        assert_eq!(c.checkbox_position(p), Some((40.0, 50.0)));
        // an explicit free style is kept, and is the object's alone
        let free = CheckboxStyle {
            fixed: false,
            ..c.checkbox_style(q)
        };
        c.set_checkbox_style(q, free);
        assert!(!c.checkbox_style(q).fixed);
        assert!(c.checkbox_style(p).fixed && c.checkbox_style(r).fixed);
    }

    #[test]
    fn a_button_takes_the_text_its_caption_has_now() {
        let mut c = crate::script::load(
            "n = 2\nt = \"Go\"\nb = Button()\nd = Button(\"Start, \\\"now\\\"\")\n\
             e = Button(t)\nf = Button(\"n: \" + n)",
        )
        .unwrap();
        let count = c.len();
        let caption = |c: &crate::Construction, label: &str| {
            let id = c.id(label).unwrap();
            assert_eq!(c.kind(id), crate::Kind::Button);
            c.control(id).unwrap().caption.clone()
        };
        let captions = ["b", "d", "e", "f"].map(|label| caption(&c, label));
        assert_eq!(captions, ["", "Start, \"now\"", "Go", "n: 2"]);
        assert_eq!(c.button_caption(c.id("b").unwrap()), "b");
        assert_eq!(count, 6);
        for line in ["g = Button(n)", "g = Button(1, 2)", "g = Button(missing)"] {
            assert!(crate::script::exec(&mut c, line).is_err(), "{line}");
            assert_eq!(c.len(), count);
        }
        let [x, y, width, height] = c.button_rect(c.id("b").unwrap());
        assert_eq!([x, y, width, height], [0.0, 0.0, 26.0, 24.0]);
    }

    #[test]
    fn a_small_explicit_slider_step_is_not_rounded_away() {
        let c = crate::script::load("a = Slider(0, 0.000000000001, 0.00000000000001)").unwrap();
        let a = c.id("a").unwrap();
        let value = c.slider_pointer_value(a, (0.054, 1.0), false).unwrap();
        assert!((value - 5e-14).abs() < 1e-28, "{value}");
    }

    #[test]
    fn a_saved_step_expression_reads_the_current_construction() {
        // "_6e" is the encoded name of the number holding the step.
        let mut c = crate::script::load(
            "n = 2\na = Slider(0, 10)\n\
             $sliderStyle(_61, true, 30, 50, 200, true, false, _, _6e)",
        )
        .unwrap();
        let a = c.id("a").unwrap();
        let n = c.id("n").unwrap();
        assert_eq!(c.slider_pointer_value(a, (0.54, 1.0), false), Some(6.0));
        c.set_number(n, 0.5).unwrap();
        assert_eq!(c.slider_pointer_value(a, (0.54, 1.0), false), Some(5.5));
    }

    #[test]
    fn input_box_caption_leaves_room_to_the_left_of_the_field() {
        let c = crate::script::load("field = $inputBox(, _56616c7565)\nempty = $inputBox(, _)")
            .unwrap();
        let id = c.id("field").unwrap();
        assert_eq!(c.input_box_caption(id), "Value");
        assert!(c.input_box_rect(id)[0] > 30.0);
        assert_eq!(c.input_box_caption(c.id("empty").unwrap()), "empty");
    }

    #[test]
    fn input_box_shows_a_linked_angle_in_degrees() {
        let c = crate::script::load("a = 30°\nfield = $inputBox(a, _)").unwrap();
        assert_eq!(c.input_box_text(c.id("field").unwrap()), "30°");
    }

    #[test]
    fn input_box_is_as_wide_as_its_saved_length() {
        let c = crate::script::load(
            "field = $inputBox(, _)\n$inputBoxStyle(_6669656c64, 40, 50, 2147483647)",
        )
        .unwrap();
        let field = c.id("field").unwrap();
        assert_eq!(c.input_box_style(field).length, i32::MAX);
        let [x, y, width, height] = c.input_box_rect(field);
        assert!(x > 40.0);
        assert_eq!([y, width, height], [50.0, 27_831_388_065.0, 30.0]);
    }
}
