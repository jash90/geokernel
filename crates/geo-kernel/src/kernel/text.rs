// The pixel alignment rules below are adapted from GeoGebra, commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74, source/shared/common/src/main/java/
// org/geogebra/common/euclidian/draw/AlignDrawText.java and DrawText.java,
// org/geogebra/common/euclidian/EuclidianStatic.java, and
// org/geogebra/common/util/StringUtil.java.
// The definedness of anchored text follows org/geogebra/common/kernel/geos/GeoText.java
// at the same revision.
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The presentation of a text, alongside its separately stored string.

use super::{Construction, Id, Kind, Value};

/// A pixel position relative to the canvas or an anchor in the world.
/// The generic parameter lets script directives refer to a point by label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextPosition<Point = Id> {
    Origin,
    World {
        x: f64,
        y: f64,
    },
    Point(Point),
    Screen {
        x: f64,
        y: f64,
    },
    /// A point whose coordinates are interpreted as pixels in legacy files.
    ScreenPoint(Point),
    Undefined,
}

impl<P> TextPosition<P> {
    pub fn is_screen(&self) -> bool {
        matches!(self, Self::Screen { .. } | Self::ScreenPoint(_))
    }

    fn point(self) -> Option<P> {
        match self {
            Self::Point(point) | Self::ScreenPoint(point) => Some(point),
            _ => None,
        }
    }

    pub fn try_map_point<Q, E>(
        self,
        map: impl FnOnce(P) -> Result<Q, E>,
    ) -> Result<TextPosition<Q>, E> {
        Ok(match self {
            Self::Origin => TextPosition::Origin,
            Self::World { x, y } => TextPosition::World { x, y },
            Self::Point(point) => TextPosition::Point(map(point)?),
            Self::Screen { x, y } => TextPosition::Screen { x, y },
            Self::ScreenPoint(point) => TextPosition::ScreenPoint(map(point)?),
            Self::Undefined => TextPosition::Undefined,
        })
    }
}

/// A `StringTemplate` that `toValueString` can print an object in, besides
/// the Algebra view's own text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueTemplate {
    /// `algebraTemplate`: the default template's expression syntax.
    Algebra,
    /// `xmlTemplate`: full-precision numbers, commands in square brackets
    /// and a bracket around every product.
    Xml,
    /// `testTemplate`: the XML string type with localized commands; only
    /// lines print here, as in the XML template.
    Test,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFont {
    pub size: f64,
    pub serif: bool,
    pub bold: bool,
    pub italic: bool,
}

impl Default for TextFont {
    fn default() -> Self {
        Self {
            size: 1.0,
            serif: false,
            bold: false,
            italic: false,
        }
    }
}

/// Properties of a text, including the layout supplied by its command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPresentation {
    pub position: TextPosition,
    /// A command supplies and controls the anchor, so the text cannot be dragged.
    pub fixed: bool,
    pub latex: bool,
    pub size: f64,
    pub serif: bool,
    pub bold: bool,
    pub italic: bool,
    pub offset: [i32; 2],
    pub horizontal: Option<i32>,
    pub vertical: Option<i32>,
}

impl Default for TextPresentation {
    fn default() -> Self {
        Self {
            position: TextPosition::Origin,
            fixed: false,
            latex: false,
            size: 1.0,
            serif: false,
            bold: false,
            italic: false,
            offset: [0, 0],
            horizontal: None,
            vertical: None,
        }
    }
}

/// The box of the drawable of a text as it was drawn last, in pixels, and
/// the view that maps it (`Drawable.labelRectangle`, `GeoText.boundingBox`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct TextBox {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    view: [f64; 6],
    /// Whether the text became undefined after this drawing.
    stale: bool,
}

impl TextPresentation {
    /// Whether the text keeps its place on the screen.
    fn on_screen(self) -> bool {
        matches!(
            self.position,
            TextPosition::Screen { .. } | TextPosition::ScreenPoint(_)
        )
    }

    /// Saved font multiplier converted to drawing points.
    pub fn drawing_size(self, base: f32) -> f32 {
        (f64::from(base) * self.size).floor().clamp(4.0, 256.0) as f32
    }

    /// Placement before alignment, using the caller's world-to-pixel map.
    pub fn pixel_anchor(
        self,
        c: &Construction,
        project: impl Fn(f64, f64) -> (f64, f64),
    ) -> Option<(f64, f64)> {
        let offset = |x, y| (x + f64::from(self.offset[0]), y + f64::from(self.offset[1]));
        let world = |x, y| {
            let (sx, sy) = project(x, y);
            // Screen projection rounds halfway values up before applying offsets.
            offset((sx + 0.5).floor(), (sy + 0.5).floor())
        };
        let (x, y) = match self.position {
            TextPosition::Origin => {
                let (x, y) = project(0.0, 0.0);
                offset(x.trunc(), y.trunc())
            }
            TextPosition::World { x, y } => world(x, y),
            TextPosition::Screen { x, y } => (x.trunc(), y.trunc()),
            TextPosition::Point(point) | TextPosition::ScreenPoint(point) => {
                let Value::Point { x, y } = c.value(point) else {
                    return None;
                };
                if matches!(self.position, TextPosition::ScreenPoint(_)) {
                    (x.trunc(), y.trunc())
                } else {
                    world(x, y)
                }
            }
            TextPosition::Undefined => return None,
        };
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }

    /// Top left of a formula or plain text block at its saved anchor.
    pub fn aligned_top_left(
        self,
        [mut x, mut y]: [f32; 2],
        [width, height]: [f32; 2],
        first_height: f32,
        baseline: f32,
    ) -> [f32; 2] {
        if self.horizontal.is_some() || self.vertical.is_some() {
            x += match self.horizontal {
                Some(-1) => 1.0 - width,
                Some(0) => 3.0 - (width / 2.0).floor(),
                _ => 6.0,
            };
            let remaining = height - first_height;
            y += match (self.latex, self.vertical) {
                (true, Some(-1)) => 6.0,
                (true, Some(0)) => 7.0 - height / 2.0,
                (true, _) => -height,
                (false, Some(-1)) => first_height + 6.0,
                (false, Some(0)) => remaining / 2.0,
                (false, _) => -remaining,
            };
            x = x.trunc();
            y = y.trunc();
        }
        if !self.latex {
            y -= baseline;
        }
        [x, y]
    }
}

/// Properties assigned after creation, for example by a saved construction.
/// Unassigned properties continue to follow their definition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextOverrides<P = Id> {
    pub position: Option<TextPosition<P>>,
    pub latex: Option<bool>,
    pub font: Option<TextFont>,
    pub offset: Option<[i32; 2]>,
    /// The rounding of the numbers in a dependent text (`<decimals>`,
    /// `<significantfigures>`).
    pub rounding: Option<super::control::NumberRounding>,
}

/// How the numbers of a text print: with its own rounding (the template
/// `printDecimals` or `printFigures`, scientific past 20 digits), or with the
/// document's (the kernel's formats, scientific past 16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TextRounding {
    pub(crate) rounding: super::control::NumberRounding,
    pub(crate) own: bool,
}

impl<P> Default for TextOverrides<P> {
    fn default() -> Self {
        Self {
            position: None,
            latex: None,
            font: None,
            offset: None,
            rounding: None,
        }
    }
}

/// The headless drawable uses GFontCommon and TextLayoutCommon, with
/// StringUtil.estimateLength for string advances and DrawEquationStub for
/// formulas. The canvas measures its glyphs separately for painting.
fn headless_box(text: &str, size: f64, latex: bool) -> (f64, f64) {
    if !latex {
        let mut lines = text.split_inclusive('\n').peekable();
        let mut width = 0.0_f64;
        let mut count = 0;
        while let Some(line) = lines.next() {
            let line = if lines.peek().is_some() {
                line.strip_suffix('\n').unwrap_or(line)
            } else {
                line
            };
            count += 1;
            width = width.max(indexed_advance(line, size));
        }
        return (width, (1.5 * size * f64::from(count.max(1))).trunc());
    }

    // EuclidianStatic.blockSplit splits the reversed string, dropping
    // empty fields at its end, then inserts one empty leading text block.
    let text = if text.starts_with('$') {
        &text[text.len() - text.trim_start_matches('$').len() - 1..]
    } else {
        text
    };
    let mut previous = None;
    let mut blocks = text.split(|ch| {
        let delimiter = ch == '$' && previous != Some('\\');
        previous = Some(ch);
        delimiter
    });
    let first = blocks.next().unwrap_or_default();
    let mut blocks = blocks.peekable();
    let (mut width, mut line_width, mut lines) = (0.0_f64, 0.0, 1);
    if blocks.peek().is_some() {
        // The blocks alternate between text and zero-width formulas.
        for block in std::iter::once(first).chain(blocks.skip(1).step_by(2)) {
            for (i, line) in block.split('\n').enumerate() {
                if i != 0 {
                    lines += 1;
                    width = width.max(line_width);
                    line_width = 0.0;
                }
                line_width += indexed_advance(&line.replace("\\$", "$"), size);
            }
        }
    }
    (
        width.max(line_width),
        (size + (size * 0.5).trunc()) * f64::from(lines),
    )
}

fn indexed_advance(text: &str, size: f64) -> f64 {
    let mut text = text.encode_utf16();
    let index_size = (size * 0.9).trunc().max(8.0);
    let (mut width, mut depth) = (0.0, 0_usize);
    while let Some(unit) = text.next() {
        match unit {
            95 => match text.next() {
                Some(123) => depth += 1,
                // Even a single index character goes through
                // StringUtil.estimateLength, where '_' has negative advance
                // and '}' has none.
                Some(95) => width += (0.7_f64 - 1.0) * 0.5 * index_size,
                Some(125) | None => {}
                Some(_) => width += index_size * 0.5,
            },
            125 => depth = depth.saturating_sub(1),
            _ => width += if depth == 0 { size } else { index_size } * 0.5,
        }
    }
    width.round()
}

#[cfg(test)]
#[test]
fn text_pixel_bounds_measure_only_the_bounded_unicode_prefix() {
    let prefix = "x".repeat(4095);
    let c = crate::script::load(&format!(
        "head = \"{prefix}\"\nfull = \"{prefix}é{}\"",
        "x".repeat(4096)
    ))
    .unwrap();
    let bounds = |label| {
        c.text_pixel_rect(c.id(label).unwrap(), |x, y| (x, y))
            .unwrap()
    };
    assert_eq!(bounds("head"), bounds("full"));
}

impl Construction {
    /// Painted text bounds in pixels for callers without a text layout cache.
    pub fn text_pixel_rect(
        &self,
        id: Id,
        to_pixels: impl Fn(f64, f64) -> (f64, f64),
    ) -> Option<[f32; 4]> {
        self.text_pixel_rect_with_font(id, to_pixels, 16.0)
    }

    fn text_pixel_rect_with_font(
        &self,
        id: Id,
        to_pixels: impl Fn(f64, f64) -> (f64, f64),
        font: f32,
    ) -> Option<[f32; 4]> {
        let source = self.text(id).filter(|text| !text.is_empty())?;
        let source = &source[..source.floor_char_boundary(source.len().min(4096))];
        let style = self.text_presentation(id)?;
        let (x, y) = style.pixel_anchor(self, to_pixels)?;
        let size = style.drawing_size(font);
        let face = geo_latex::Face {
            bold: style.bold,
            italic: style.italic,
            monospace: false,
        };
        let (extent, first_height, baseline) = if style.latex {
            (
                geo_latex::layout(source, size, geo_latex::Style::Display, face).size(),
                0.0,
                0.0,
            )
        } else {
            let metrics =
                geo_latex::plain_metrics(source, size, style.serif, style.bold, style.italic);
            (
                [metrics.width, metrics.height],
                metrics.line_height,
                metrics.baseline,
            )
        };
        let [x, y] = style.aligned_top_left([x as f32, y as f32], extent, first_height, baseline);
        let [width, height] = extent;
        (width > 0.0 && height > 0.0).then_some([x, y, x + width, y + height])
    }

    /// Publishes the canvas base font for objects that read text bounds.
    pub fn set_text_layout_font(&mut self, font: f32) -> bool {
        if !font.is_finite() || font <= 0.0 || self.text_layout_font == Some(font) {
            return false;
        }
        self.text_layout_font = Some(font);
        self.update_view_readers()
    }

    /// How to display a text. An anchor point is read from the live construction.
    pub fn text_presentation(&self, id: Id) -> Option<TextPresentation> {
        if self.defs.get(id.0)?.kind() != Kind::Text {
            return None;
        }
        let mut style = crate::expr::text_presentation(self, id).unwrap_or_default();
        if let Some(saved) = self.text_presentations.get(&id) {
            style.position = saved.position.unwrap_or(style.position);
            style.latex = saved.latex.unwrap_or(style.latex);
            if let Some(font) = saved.font {
                style.size = font.size;
                style.serif = font.serif;
                style.bold = font.bold;
                style.italic = font.italic;
            }
            style.offset = saved.offset.unwrap_or(style.offset);
        }
        Some(style)
    }

    pub fn text_position(&self, id: Id) -> Option<TextPosition> {
        Some(self.text_presentation(id)?.position)
    }

    /// Records the box of the drawable of a text with a corner, as
    /// `DrawText.update` does. An undefined text leaves it where it was, at
    /// the pixel origin and empty when the text was never drawn. A text
    /// without a corner keeps the box it was added with
    /// (`DrawText.needsBoundingBoxUpdate`), also for a corner that is made
    /// once the text is undefined (`openforms-textanchor-002`).
    pub(super) fn place_text(&mut self, id: Id) {
        if let Some(drawn) = self.text_box(id) {
            self.text_boxes.insert(id.0, drawn);
            return;
        }
        if self
            .text_presentation(id)
            .is_none_or(|style| style.on_screen())
        {
            return;
        }
        let empty = self.empty_text_box();
        let drawn = self.text_boxes.entry(id.0).or_insert(empty);
        if !drawn.stale {
            // A replay needs the edit that drew this box.
            drawn.stale = true;
            self.last_update_requires_replay = true;
        }
    }

    fn empty_text_box(&self) -> TextBox {
        TextBox {
            view: self.view(),
            stale: true,
            ..TextBox::default()
        }
    }

    /// A reload makes every drawable anew: an undefined text loses the box
    /// of its last drawing. Returns whether a box changed.
    pub fn reset_text_boxes(&mut self) -> bool {
        let empty = self.empty_text_box();
        let texts: Vec<usize> = self
            .text_boxes
            .iter()
            .filter(|&(_, drawn)| drawn.stale && *drawn != empty)
            .map(|(&i, _)| i)
            .collect();
        if texts.is_empty() {
            return false;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for i in texts {
            self.text_boxes.insert(i, empty);
            for child in self.children[i].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        self.propagate_dirty(dirty, 0);
        true
    }

    /// The box of a defined text in the plane, in the current view.
    fn text_box(&self, id: Id) -> Option<TextBox> {
        const HEADLESS_FONT_SIZE: f64 = 12.0;
        const MARGIN: f64 = 3.0;
        let style = self.text_presentation(id)?;
        if style.on_screen() {
            return None;
        }
        let text = self.text(id)?;
        if !crate::expr::IntersectionWork::new().charge(text.len() as u64) {
            return None;
        }
        let view = self.view();
        let [xmin, _, _, ymax, xs, ys] = view;
        let (x_zero, y_zero) = (-xmin * xs, ymax * ys);
        let project = |x, y| (x_zero + x * xs, y_zero - y * ys);
        if let Some([left, top, right, bottom]) = self
            .text_layout_font
            .and_then(|font| self.text_pixel_rect_with_font(id, project, font))
        {
            return Some(TextBox {
                left: f64::from(left) - MARGIN,
                top: f64::from(top) - MARGIN,
                width: f64::from(right - left) + 2.0 * MARGIN,
                height: f64::from(bottom - top) + 2.0 * MARGIN,
                view,
                stale: false,
            });
        }
        let (x, y) = style.pixel_anchor(self, project)?;
        let size = (HEADLESS_FONT_SIZE * style.size).max(4.0).trunc();
        let (width, height) = headless_box(text, size, style.latex);
        let width = width + 2.0 * MARGIN;
        let height = height + 2.0 * MARGIN;
        let [x, y] = style
            .aligned_top_left(
                [x as f32, y as f32],
                [width as f32, height as f32],
                size as f32,
                0.0,
            )
            .map(f64::from);
        Some(TextBox {
            left: x - MARGIN,
            top: y - MARGIN - if style.latex { 0.0 } else { size },
            width,
            height,
            view,
            stale: false,
        })
    }

    /// The world-coordinate corners of the text drawable, from
    /// bottom left counter-clockwise.
    pub(crate) fn text_corner(&self, id: Id, index: i32) -> Option<(f64, f64)> {
        if self.text_presentation(id)?.on_screen() {
            return None;
        }
        let drawn = match self.text_box(id) {
            Some(drawn) => drawn,
            None => self.text_boxes.get(&id.0).copied()?,
        };
        let [xmin, _, _, ymax, xs, ys] = drawn.view;
        let (x_zero, y_zero) = (-xmin * xs, ymax * ys);
        let left = (drawn.left - x_zero) / xs;
        let top = (y_zero - drawn.top) / ys;
        let right = left + drawn.width / xs;
        let bottom = top - drawn.height / ys;
        let point = match index {
            1 => (left, bottom),
            2 => (right, bottom),
            3 => (right, top),
            4 => (left, top),
            _ => return None,
        };
        (point.0.is_finite() && point.1.is_finite()).then_some(point)
    }

    /// GeoText.isDefined also tests the start point. Keep the underlying
    /// string so that a point recovering can reveal it again.
    pub(super) fn text_anchor_defined(&self, id: Id) -> bool {
        match self
            .text_presentations
            .get(&id)
            .and_then(|props| props.position)
        {
            Some(TextPosition::Point(point) | TextPosition::ScreenPoint(point)) => {
                self.stored_value(point).is_defined()
            }
            Some(TextPosition::Undefined) => false,
            _ => true,
        }
    }

    pub(super) fn saved_text_anchor(&self, id: Id) -> Option<Id> {
        self.text_presentations.get(&id)?.position?.point()
    }

    /// The saved or explicitly edited mode, before the expression default.
    pub fn text_latex_override(&self, id: Id) -> Option<bool> {
        self.text_presentations.get(&id)?.latex
    }

    /// The rounding of a dependent text's numbers: the one the properties
    /// window set, else the saved one (`GeoText.getStringTemplate`). A free
    /// text has none (`GeoText.setPrintDecimals` needs a parent algorithm).
    pub fn text_rounding(&self, id: Id) -> Option<super::control::NumberRounding> {
        // a text being created has no definition yet, nor a rounding
        if !self.is_text(id) || self.is_independent_text(id) {
            return None;
        }
        let appearance = self.appearance(id);
        if appearance.default_rounding {
            return None;
        }
        appearance
            .input_rounding
            .or_else(|| self.text_presentations.get(&id)?.rounding)
    }

    /// The rounding the numbers of the text `id` print with: its own, else
    /// the document's (`StringTemplate.defaultTemplate` takes the kernel's
    /// `nf` and `sf`). `None` is the document's default of two places.
    pub(crate) fn text_number_rounding(&self, id: Id) -> Option<TextRounding> {
        match self.text_rounding(id) {
            Some(rounding) => Some(TextRounding {
                rounding,
                own: true,
            }),
            None => self.document_text_rounding(),
        }
    }

    /// The document's rounding of the numbers of a text without its own,
    /// unless it is the default of two places.
    pub(crate) fn document_text_rounding(&self) -> Option<TextRounding> {
        (self.number_rounding != super::control::NumberRounding::default()).then_some(
            TextRounding {
                rounding: self.number_rounding,
                own: false,
            },
        )
    }

    fn is_text(&self, id: Id) -> bool {
        self.defs
            .get(id.0)
            .is_some_and(|def| def.kind() == Kind::Text)
    }

    /// Prints a text again after its rounding changed.
    pub(crate) fn refresh_text_rounding(&mut self, id: Id) {
        let Some(&super::Def::Expr(def)) = self.defs.get(id.0) else {
            return;
        };
        if (def.kind() == Kind::Text
            || (def.kind() == Kind::List && crate::expr::has_literal_text_items(self, def)))
            && self.update_expr(id.0, def)
        {
            self.propagate(id);
        }
    }

    /// A number can change from a decimal to an exact fraction without
    /// changing value. Only texts with fraction support need a new string.
    pub(crate) fn refresh_symbolic_texts(&mut self, number: Id) -> usize {
        let Some(children) = self.children.get(number.0) else {
            return 0;
        };
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for child in children.iter() {
            if self.is_text(child) && self.symbolic_mode(child) {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        if dirty.len == 0 {
            self.dirty = dirty;
            return 0;
        }
        self.propagate_dirty(dirty, 0)
    }

    /// A table may be nested inside a numeric reader, such as Length.
    pub fn initial_frequency_table(&self, id: Id) -> bool {
        matches!(self.def(id), super::Def::Expr(d) if crate::expr::initial_frequency_table(self,d))
    }

    /// The one-time template change after an XML or undo load. A marker
    /// on another expression or a second marker cannot trigger a replay.
    pub fn read_frequency_table(&mut self, id: Id) -> bool {
        let super::Def::Expr(def) = self.def(id) else {
            return false;
        };
        if !crate::expr::initial_frequency_table(self, def) {
            return false;
        }
        if self.update_expr(id.0, def) {
            self.propagate(id);
        }
        true
    }

    /// File colours are applied after the expressions that display them.
    pub fn refresh_table_text_colors(&mut self) {
        let tables: Vec<_> = self
            .ids()
            .filter(|&id| {
                matches!(self.def(id), super::Def::Expr(def) if def.kind() == Kind::Text
                    && crate::expr::uses_table_text(self, def))
            })
            .collect();
        for id in tables {
            self.refresh_text_rounding(id);
        }
    }

    /// `AlgoTableText.dependsOnInputStyle`: a named cell can be reached
    /// through one or more list inputs whose values did not change.
    pub(super) fn refresh_tables_for_style(&mut self, id: Id) {
        let Some(children) = self.children.get(id.0) else {
            return;
        };
        let mut pending: Vec<_> = children.iter().collect();
        let mut seen = std::collections::BTreeSet::new();
        let mut tables = Vec::new();
        while let Some(child) = pending.pop() {
            if !seen.insert(child) {
                continue;
            }
            let def = self.def(child);
            if matches!(def, super::Def::Expr(d) if crate::expr::contains_table_text(self, d)) {
                tables.push(child);
            }
            if def.kind() == Kind::List {
                pending.extend(self.children[child.0].iter());
            }
        }
        if !tables.is_empty() {
            let mut dirty = std::mem::take(&mut self.dirty);
            dirty.fit(self.len());
            for table in tables {
                dirty.insert(self.evaluation_rank(table));
            }
            self.propagate_dirty(dirty, 0);
        }
    }

    pub(crate) fn apply_text_properties(
        &mut self,
        id: Id,
        props: TextOverrides,
    ) -> Result<(), String> {
        if self
            .defs
            .get(id.0)
            .is_none_or(|def| def.kind() != Kind::Text)
        {
            return Err("text properties need a text object".into());
        }
        if let Some(TextPosition::Point(point) | TextPosition::ScreenPoint(point)) = props.position
        {
            if self
                .defs
                .get(point.0)
                .is_none_or(|def| def.kind() != Kind::Point)
            {
                return Err("a text anchor must be a point".into());
            }
        }
        if let Some(position) = props.position {
            let old_anchor = self.saved_text_anchor(id);
            let new_anchor = position.point();
            if new_anchor != old_anchor {
                let mut parents = self.read_ids(&self.def(id));
                let remove = old_anchor.filter(|old| !parents.contains(old));
                let add = new_anchor.filter(|new| !parents.contains(new));
                if let Some(anchor) = add {
                    parents.push(anchor);
                    if self.dependency_needs_reorder(anchor, id) {
                        let changed = std::collections::BTreeMap::from([(id, parents)]);
                        let loci = self.locus_order_inputs()?;
                        let order = self.replacement_order(&changed, &loci, self.len())?;
                        self.install_replacement_order(order);
                    }
                    self.children[anchor.0].insert(id);
                }
                if let Some(anchor) = remove {
                    self.children[anchor.0].remove(id);
                }
            }
        }
        let anchor_was_defined = self.text_anchor_defined(id);
        let current = self.text_presentations.entry(id).or_default();
        let font_changed = props.font.is_some() && props.font != current.font;
        let latex_changed = props.latex.is_some() && props.latex != current.latex;
        let template_changed =
            latex_changed || props.rounding.is_some() && props.rounding != current.rounding;
        current.position = props.position.or(current.position);
        current.latex = props.latex.or(current.latex);
        current.font = props.font.or(current.font);
        current.offset = props.offset.or(current.offset);
        current.rounding = props.rounding.or(current.rounding);
        let value_changed = if template_changed {
            matches!(self.def(id), super::Def::Expr(def) if self.update_expr(id.0, def))
        } else if anchor_was_defined != self.text_anchor_defined(id) {
            let previous = self.values[id.0];
            self.values[id.0] = if !anchor_was_defined && self.text(id).is_some() {
                Value::Text
            } else {
                Value::Undefined
            };
            self.values[id.0] != previous
        } else {
            false
        };
        let has_corner = self.has_text_corner(id);
        if has_corner {
            self.place_text(id);
        }
        if value_changed || has_corner {
            self.propagate(id);
        }
        if font_changed || latex_changed {
            self.refresh_tables_for_style(id);
        }
        Ok(())
    }

    pub(super) fn discard_text_presentations(&mut self, len: usize) {
        self.text_presentations.retain(|id, props| {
            if id.0 >= len {
                return false;
            }
            if let Some(TextPosition::Point(point) | TextPosition::ScreenPoint(point)) =
                props.position
            {
                if point.0 >= len {
                    props.position = Some(match self.values[point.0] {
                        Value::Point { x, y }
                            if matches!(props.position, Some(TextPosition::ScreenPoint(_))) =>
                        {
                            TextPosition::Screen {
                                x: f64::from(x as i32),
                                y: f64::from(y as i32),
                            }
                        }
                        Value::Point { x, y } => TextPosition::World { x, y },
                        _ => TextPosition::Undefined,
                    });
                }
            }
            true
        });
    }
}

#[test]
fn table_text_follows_font_edits_through_a_named_row() {
    let mut c =
        crate::script::load("cell = \"hello world\"\nrow = {cell}\nt = TableText(row)").unwrap();
    let cell = c.id("cell").unwrap();
    let table = c.id("t").unwrap();
    assert!(c.text(table).unwrap().contains(r"\text{hello world}"));

    c.apply_text_properties(
        cell,
        TextOverrides {
            font: Some(TextFont {
                bold: true,
                italic: true,
                ..TextFont::default()
            }),
            ..TextOverrides::default()
        },
    )
    .unwrap();
    assert!(c
        .text(table)
        .unwrap()
        .contains(r"\textit{\textbf{hello world}}"));
}

#[test]
fn text_corners_follow_the_canvas_formula_metrics_and_font_size() {
    let mut c = crate::script::load(
        r#"T = Text("\frac{1}{2}", (0, 0), false, true)
A = Corner(T, 1)
B = Corner(T, 3)"#,
    )
    .unwrap();
    let a = c.id("A").unwrap();
    let b = c.id("B").unwrap();
    let t = c.id("T").unwrap();
    let headless = c.point(b).unwrap();
    assert!(c.set_text_layout_font(20.0));
    assert_ne!(c.point(b).unwrap(), headless);
    let [xmin, _, _, ymax, xs, ys] = c.view();
    let [left, top, right, bottom] = c
        .text_pixel_rect_with_font(t, |x, y| ((x - xmin) * xs, (ymax - y) * ys), 20.0)
        .unwrap();
    let (ax, ay) = c.point(a).unwrap();
    let (bx, by) = c.point(b).unwrap();
    assert!(((bx - ax) * xs - (f64::from(right - left) + 6.0)).abs() < 1e-8);
    assert!(((by - ay) * ys - (f64::from(bottom - top) + 6.0)).abs() < 1e-8);
    assert!(c.set_text_layout_font(30.0));
    assert!(c.point(b).unwrap().0 > bx);
}

#[test]
fn saved_text_anchor_controls_definedness_and_recovers_after_live_edits() {
    let mut c =
        crate::script::load("n=1\nP=(sqrt(n),0)\nv=2\ns=\"sample: \"+v\nb=IsDefined(s)").unwrap();
    let (n, p, v, s, b) = (
        c.id("n").unwrap(),
        c.id("P").unwrap(),
        c.id("v").unwrap(),
        c.id("s").unwrap(),
        c.id("b").unwrap(),
    );
    let position = |c: &mut Construction, pos| {
        c.apply_text_properties(
            s,
            TextOverrides {
                position: Some(pos),
                ..TextOverrides::default()
            },
        )
        .unwrap();
    };
    let check = |c: &Construction, defined| {
        assert_eq!(c.value(s).is_defined(), defined);
        assert_eq!(c.value(b), Value::Bool(defined));
    };
    c.set_number(n, -1.0).unwrap();
    position(&mut c, TextPosition::Point(p));
    check(&c, false);
    c.set_number(v, 3.0).unwrap();
    check(&c, false);
    c.set_number(n, 4.0).unwrap();
    check(&c, true);
    assert_eq!(c.text(s), Some("sample: 3"));
    c.set_number(n, -1.0).unwrap();
    check(&c, false);
    position(&mut c, TextPosition::Origin);
    check(&c, true);
    position(&mut c, TextPosition::ScreenPoint(p));
    check(&c, false);
    c.set_number(n, 9.0).unwrap();
    check(&c, true);
}
