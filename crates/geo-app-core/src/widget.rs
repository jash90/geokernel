//! How buttons and input boxes look: the saved font, alignment and the
//! fixed size of a button (`DrawButtonWidget`, `DrawInputBox`). No drawing
//! calls.

use geo_import::export::ObjectStyle;
use geo_kernel::kernel::control::{
    button_size, button_text_width, formula_field, BUTTON_FONT_SIZE,
};
use geo_kernel::kernel::{Construction, Id, Kind};
use std::cell::RefCell;
use std::collections::HashMap;

type FormulaSize = (u32, geo_latex::Face, [f64; 2]);

thread_local! {
    static FORMULA_SIZES: RefCell<HashMap<String, FormulaSize>> = RefCell::default();
}

/// The width and height of a formula, kept for the next frame.
fn formula_size(source: &str, size: f32, face: geo_latex::Face) -> [f64; 2] {
    let bits = size.to_bits();
    FORMULA_SIZES.with_borrow_mut(|sizes| {
        if let Some(&(_, _, found)) = sizes.get(source).filter(|s| (s.0, s.1) == (bits, face)) {
            return found;
        }
        let layout = geo_latex::layout(source, size, geo_latex::Style::Display, face);
        let measured = layout.size().map(f64::from);
        if sizes.len() >= MAX_KEPT_FORMULAS {
            sizes.clear();
        }
        sizes.insert(source.to_owned(), (bits, face, measured));
        measured
    })
}

/// `App.getFontSize` of a new desktop document.
pub const APP_FONT_SIZE: f64 = 16.0;
/// `DrawInputBox.TF_WIDTH_FACTOR`.
const TF_WIDTH_FACTOR: f64 = 0.81;
/// `DrawInputBox.TF_HEIGHT_FACTOR`.
const TF_HEIGHT_FACTOR: f64 = 1.22;
/// `DrawInputBox.TF_MARGIN_VERTICAL`.
const TF_MARGIN_VERTICAL: f64 = 10.0;
/// `DrawInputBox.MIN_HEIGHT`.
const MIN_HEIGHT: f64 = 24.0;
/// The most characters of a plain caption that a button is measured and
/// painted with.
const MAX_DRAWN_CAPTION: usize = 4096;
/// The most formulas of buttons and input boxes whose sizes are kept.
const MAX_KEPT_FORMULAS: usize = 2048;
/// A hostile file must not ask for a font larger than the window.
const MAX_MULTIPLIER: f64 = 20.0;

/// Whether the list `id` is drawn as a drop-down list (`<comboBox
/// val="true"/>`): what the properties window set, else what the file saved.
pub fn is_drop_down(c: &Construction, id: Id) -> bool {
    c.kind(id) == Kind::List
        && crate::properties::file_tag(c, None, id, "comboBox", "val") == Some("true")
}

/// Display and editor strings of the wrong text that an input box keeps
/// until its object is defined (`AlgoInputBox.compute`).
pub fn input_box_draft<'a>(
    c: &'a Construction,
    saved: Option<&'a ObjectStyle>,
    id: Id,
) -> Option<(&'a str, &'a str)> {
    if c.value(c.input_box_link(id)?).is_defined() {
        return None;
    }
    let tags = crate::properties::file_tags(c, saved, id);
    let eval = tags.attr("tempUserInput", "eval")?;
    let display = if c.symbolic_mode(id) {
        tags.attr("tempUserInput", "display").unwrap_or(eval)
    } else {
        eval
    };
    Some((display, eval))
}

/// GeoButton and GeoInputBox both default to a pixel offset. A start
/// point without an absolute flag is in construction coordinates.
pub(crate) fn placement(c: &Construction, id: Id) -> (bool, (f64, f64)) {
    if let Some(anchor) = c.widget_anchor(id) {
        return anchor;
    }
    let [x, y] = if c.kind(id) == Kind::InputBox {
        c.input_box_style(id).position
    } else {
        c.appearance(id).label_offset.map(Option::unwrap_or_default)
    };
    (true, (f64::from(x), f64::from(y)))
}

pub fn screen_position(c: &Construction, id: Id, t: &crate::interact::ViewTransform) -> [f64; 2] {
    let (screen, (x, y)) = placement(c, id);
    if screen {
        return [x, y];
    }
    let (x, y) = t.world_to_screen(x, y);
    [x, y].map(|v| f64::from((v + 0.5).floor() as i32))
}

pub(crate) fn anchor_attributes(screen: bool, (x, y): (f64, f64)) -> Vec<(String, String)> {
    let mut tag = vec![
        ("x".into(), x.to_string()),
        ("y".into(), y.to_string()),
        ("z".into(), "1".into()),
    ];
    if screen {
        tag.push(("absolute".into(), "true".into()));
    }
    tag
}

/// The horizontal alignment of the text of an input box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// The part of a caption above its baseline (`TextSizeUtil`: less when a
/// letter hangs below it).
pub fn caption_ascent(text: &str, size: f64) -> f64 {
    const DESCENDERS: &str = "µỳŷĵŗţķşķļçņỹğĝģýgjyξβψγης\u{444}\u{449}\u{446}\u{d71}\u{d6c}\u{d6b}\u{d33}\u{d67}\u{630}\u{648}\u{635}\u{628}\u{631}\u{64d}\u{633}\u{62e}\u{64a}";
    size * if text.contains(|letter| DESCENDERS.contains(letter)) {
        0.75
    } else {
        0.8
    }
}

/// The saved look of a widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The font size as a multiple of the default.
    pub multiplier: f64,
    pub serif: bool,
    pub bold: bool,
    pub italic: bool,
    pub align: Align,
    /// Whether a text object is the caption, also before one is chosen. That
    /// of an input box ends at the saved x, to the left of the field.
    pub dynamic_caption: bool,
    /// The text a button shows as its caption.
    pub caption_text: Option<Id>,
    /// Native size of a button picture in pixels.
    pub picture_size: Option<[u32; 2]>,
    /// The size of a button with a fixed size, in pixels.
    pub fixed_size: Option<[f64; 2]>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            multiplier: 1.0,
            serif: false,
            bold: false,
            italic: false,
            align: Align::Left,
            dynamic_caption: false,
            caption_text: None,
            picture_size: None,
            fixed_size: None,
        }
    }
}

/// Where an input box is painted, hit and edited.
#[derive(Clone, Debug, PartialEq)]
pub struct InputField {
    pub rect: [f64; 4],
    pub formula: Option<InputFormula>,
}

/// The formula in the field of a symbolic box.
#[derive(Clone, Debug, PartialEq)]
pub struct InputFormula {
    pub source: String,
    /// Its upper left corner, with the pixel DrawEquation leaves around it.
    pub at: [f64; 2],
    /// The left edge and the width of the part of the view it is painted in.
    pub clip: [f64; 2],
}

/// `LaTeXTextRenderer.drawText` in the field `[left, top, width, height]` of
/// a plain box: the field around a formula of the size `text`, the corner of
/// the formula and its clip.
fn place_formula(
    plain: [f64; 4],
    text: [f64; 2],
    multiplier: f64,
    view_height: f64,
) -> ([f64; 4], [f64; 2], [f64; 2]) {
    let rect = formula_field(plain, text[1], multiplier, view_height);
    let [left, top, _, height] = rect;
    let width = plain[2];
    // a formula that does not fit takes less room at its sides
    let (inset, clip) = if text[0] > width - 8.0 {
        (0.0, width - 8.0)
    } else {
        (2.0, width - 14.0)
    };
    let y = top + ((height - text[1]) / 2.0 + 0.5).floor();
    (rect, [left + inset, y], [left + inset + 2.0, clip])
}

impl Look {
    /// What the file saved for the widget `id` (`saved`, else the tags a
    /// snapshot kept) with the edits of the properties window; the default
    /// look otherwise.
    pub fn of(c: &Construction, saved: Option<&ObjectStyle>, id: Id) -> Look {
        if !matches!(c.kind(id), Kind::Button | Kind::InputBox | Kind::List) {
            return Look::default();
        }
        let tags = crate::properties::file_tags(c, saved, id);
        let font = tags.widget_font();
        let style = font.map_or(0, |font| font.style);
        let multiplier = font
            .map(|font| font.multiplier)
            .filter(|m| m.is_finite() && *m > 0.0)
            .map_or(1.0, |m| m.min(MAX_MULTIPLIER));
        let align = match tags.text_align() {
            Some("center") => Align::Center,
            Some("right") => Align::Right,
            _ => Align::Left,
        };
        let fixed_size = tags
            .button_size()
            .map(|size| size.map(|side| side.min(1e5)));
        let serif = if c.kind(id) == Kind::InputBox {
            c.symbolic_mode(id) && tags.attr("contentSerif", "val") != Some("false")
        } else {
            font.is_some_and(|font| font.serif)
        };
        Look {
            multiplier,
            serif,
            bold: style & 1 != 0,
            italic: style & 2 != 0,
            align,
            dynamic_caption: c.kind(id) != Kind::List
                && crate::style::uses_dynamic_caption(c, saved, id),
            caption_text: crate::style::dynamic_caption(c, saved, id)
                .filter(|_| c.kind(id) == Kind::Button)
                .and_then(|name| c.id(name)),
            picture_size: if c.kind(id) == Kind::Button {
                crate::fill::image(c, saved, id)
                    .and_then(|image| image.widget_raster())
                    .map(|asset| asset.size())
            } else {
                None
            },
            fixed_size,
        }
    }

    /// The size of the text of an input box, in pixels.
    pub fn input_font_size(&self) -> f64 {
        f64::from(crate::describe::font_size()) * self.multiplier
    }

    /// The size of the caption of a button, in pixels.
    pub fn button_font_size(&self) -> f64 {
        (f64::from(BUTTON_FONT_SIZE) * self.multiplier)
            .trunc()
            .max(1.0)
    }

    /// `DrawButtonWidget.resize` walks the text size presets down until
    /// there is room for the caption and its margins in the fixed box.
    pub fn fitted_button_font_size(&self, mut measure: impl FnMut(f32) -> [f32; 2]) -> f32 {
        let preferred = self.button_font_size() as f32;
        let Some([width, height]) = self.fixed_size else {
            return preferred;
        };
        let mut fits = |size| {
            let [text_width, text_height] = measure(size);
            let gap = if self.picture_size.is_some() && text_width > 0.0 {
                4.0
            } else {
                0.0
            };
            f64::from(text_height).trunc() + gap + 11.0 <= height
                && f64::from(text_width).trunc() + 20.0 <= width
        };
        if fits(preferred) {
            return preferred;
        }
        let sizes = [0.5_f32, 0.7, 1.0, 1.4, 2.0, 4.0, 8.0];
        let index = [0.5, 0.8, 1.0, 1.5, 2.0, 4.0]
            .partition_point(|&threshold| self.multiplier > threshold);
        sizes[..index]
            .iter()
            .rev()
            .map(|&multiplier| (BUTTON_FONT_SIZE * multiplier).trunc())
            .find(|&size| fits(size))
            .unwrap_or_else(|| (BUTTON_FONT_SIZE * sizes[0]).trunc().min(preferred))
    }

    /// `DrawButtonWidget.preparePaint`: how much wider than its box a button
    /// with an italic caption of `size` pixels is painted.
    pub fn button_slant(&self, text: &str, size: f64) -> f64 {
        if !self.italic || self.fixed_size.is_some() {
            return 0.0;
        }
        let slant = 0.5_f64.sin() * (size - caption_ascent(text, size));
        if self.serif {
            -slant
        } else {
            slant
        }
    }

    pub fn formula_face(&self) -> geo_latex::Face {
        geo_latex::Face {
            bold: self.bold,
            italic: self.italic,
            ..Default::default()
        }
    }

    /// The field of the input box `id` with the formula of a symbolic one;
    /// `saved` as in [`Look::of`].
    pub fn input_field(
        &self,
        c: &Construction,
        saved: Option<&ObjectStyle>,
        id: Id,
        t: &crate::interact::ViewTransform,
    ) -> InputField {
        let plain = InputField {
            rect: self.screen_rect(c, id, t),
            formula: None,
        };
        if !c.symbolic_mode(id) {
            return plain;
        }
        let source = match input_box_draft(c, saved, id) {
            Some((display, _)) => display.to_owned(),
            None => c.input_box_latex(id),
        };
        if source.len() > MAX_DRAWN_CAPTION {
            return plain;
        }
        // `LatexRendererSettings.getRendererFontSize` in the plain face
        let size = self.input_font_size().round() as f32;
        let text = formula_size(&source, size, geo_latex::Face::default()).map(|v| v.ceil() + 2.0);
        let (rect, at, clip) = place_formula(plain.rect, text, self.multiplier, t.height());
        InputField {
            rect,
            formula: Some(InputFormula {
                source,
                at: at.map(|v| v + 1.0),
                clip,
            }),
        }
    }

    /// Keep caption width and widget dimensions in pixels in every view.
    pub fn screen_rect(
        &self,
        c: &Construction,
        id: Id,
        t: &crate::interact::ViewTransform,
    ) -> [f64; 4] {
        let [x, y] = screen_position(c, id, t);
        if c.kind(id) == Kind::InputBox {
            let [left, _, w, h] = self.input_box_rect(c, id);
            let inset = left - f64::from(c.input_box_style(id).position[0]);
            [x + inset, y, w, h]
        } else {
            let [_, _, w, h] = self.button_rect(c, id);
            [x, y, w, h]
        }
    }

    /// The field of the input box `id` in canvas pixels: the kernel's box
    /// for the default font, else `DrawInputBox.getPreferredWidth` and
    /// `getPreferredHeight` with the saved font after the larger caption.
    pub fn input_box_rect(&self, c: &Construction, id: Id) -> [f64; 4] {
        if self.input_font_size() == APP_FONT_SIZE && !self.dynamic_caption {
            return c.input_box_rect(id);
        }
        let style = c.input_box_style(id);
        let [x, y] = style.position.map(f64::from);
        let size = self.input_font_size();
        // DrawDynamicCaption uses CanvasDrawable.calculateBoxBounds()
        // without adding the caption width to the saved screen position.
        let caption = if self.dynamic_caption {
            0.0
        } else {
            geo_latex::plain_width(
                c.input_box_caption(id),
                size as f32,
                geo_latex::Face::default(),
            )
        };
        let width = (size * f64::from(style.length.max(1)) * TF_WIDTH_FACTOR).round();
        let height = ((size * TF_HEIGHT_FACTOR).round() + TF_MARGIN_VERTICAL).max(MIN_HEIGHT);
        [x + f64::from(caption) + 2.0, y, width, height]
    }

    /// The caption of a button as far as it is drawn: the caption is measured
    /// in every frame, and no screen shows more than its first part.
    pub fn button_caption<'a>(&self, c: &'a Construction, id: Id) -> &'a str {
        let caption = self.whole_button_caption(c, id);
        match caption.char_indices().nth(MAX_DRAWN_CAPTION) {
            Some((end, _)) if self.button_formula(c, caption).is_none() => &caption[..end],
            _ => caption,
        }
    }

    /// `DrawButtonWidget.getCaption`, none for a hidden label. A button with
    /// a picture shows no name in its place.
    fn whole_button_caption<'a>(&self, c: &'a Construction, id: Id) -> &'a str {
        if c.kind(id) == Kind::Button && !c.drawing_style(id).show_label {
            return "";
        }
        if self.dynamic_caption {
            let text = self.caption_text.and_then(|text| c.text(text));
            return text.unwrap_or_default();
        }
        if self.picture_size.is_some() {
            let caption = c
                .appearance(id)
                .caption
                .as_deref()
                .or_else(|| c.control(id).map(|control| control.caption.as_str()));
            if caption.unwrap_or_default().trim().is_empty() {
                return "";
            }
        }
        c.button_caption(id)
    }

    /// The formula in `caption`, the caption of a button
    /// (`DrawButtonWidget.isLaTeX`).
    pub fn button_formula<'a>(&self, c: &Construction, caption: &'a str) -> Option<&'a str> {
        match self.caption_text {
            Some(text) => c
                .text_presentation(text)
                .is_some_and(|style| style.latex)
                .then_some(caption),
            None => geo_kernel::kernel::control::latex_caption(caption),
        }
    }

    /// The place of the button `id` in canvas pixels: the saved size of a
    /// button with a fixed size, else the size around its caption in the
    /// saved font and its picture (`DrawButtonWidget.preparePaint`).
    pub fn button_rect(&self, c: &Construction, id: Id) -> [f64; 4] {
        let [x, y] = c
            .appearance(id)
            .label_offset
            .map(|side| f64::from(side.unwrap_or_default()));
        if let Some([width, height]) = self.fixed_size {
            return [x, y, width.trunc(), height.trunc()];
        }
        let text = self.button_caption(c, id);
        let size = self.button_font_size();
        let caption = if text.is_empty() {
            None
        } else if let Some(source) = self.button_formula(c, text) {
            Some(formula_size(source, size as f32, self.formula_face()))
        } else {
            let face = geo_latex::Face {
                bold: self.bold,
                ..Default::default()
            };
            Some([button_text_width(text, size as f32, face), size])
        };
        let picture = self.picture_size.map(|size| size.map(f64::from));
        let [mut width, height] = button_size(caption, picture);
        width += self.button_slant(text, size).abs().trunc();
        if self.serif {
            width += (width / 10.0).trunc();
            if self.italic {
                width += (width / 4.0).trunc();
            }
        }
        [x, y, width, height]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style_of(xml: &str, label: &str) -> (Construction, ObjectStyle) {
        let imported = geo_import::import(xml.as_bytes()).unwrap();
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        let style = imported.object_styles[label].clone();
        (c, style)
    }

    const FILE: &str = r#"<geogebra format="5.0"><construction>
<expression label="a" exp="1"/>
<element type="numeric" label="a"><value val="1"/></element>
<element type="textfield" label="field">
  <linkedGeo exp="a"/><length val="10"/>
  <font serif="true" sizeM="2" size="0" style="3"/>
  <textAlign val="right"/>
  <bgColor r="255" g="200" b="0" alpha="1"/>
</element>
<element type="button" label="b">
  <caption val="Go"/>
  <font serif="false" size="4" style="2"/>
  <dimensions width="120" height="40"/>
  <fixedSize val="true"/>
</element>
<element type="button" label="c">
  <caption val="Stop"/>
  <dimensions width="120" height="40"/>
  <fixedSize val="false"/>
</element>
</construction></geogebra>"#;

    /// A caption of a megabyte asks for no more work in a frame than the part
    /// that a screen can show, and a formula is laid out once.
    #[test]
    fn long_captions_of_buttons_cost_a_bounded_measurement() {
        let source = |caption: &str| {
            let caption = geo_kernel::script::text::literal(caption);
            geo_kernel::script::load(&format!("b = Button({caption})")).unwrap()
        };
        let look = Look::default();
        let long = source(&"\u{17c}i".repeat(20_000));
        let id = long.id("b").unwrap();
        let shown = look.button_caption(&long, id);
        assert_eq!(shown.chars().count(), MAX_DRAWN_CAPTION);
        assert!(look.button_rect(&long, id)[2] > 10_000.0);
        // a formula is not cut
        let formula = format!("${}$", "x+".repeat(3_000));
        let c = source(&formula);
        let id = c.id("b").unwrap();
        assert_eq!(look.button_caption(&c, id), formula);
        let first = look.button_rect(&c, id);
        let kept = |c: &Construction| {
            let caption = look.button_caption(c, id);
            let source = look.button_formula(c, caption).unwrap();
            FORMULA_SIZES.with_borrow(|sizes| sizes.get(source).map(|size| size.2))
        };
        assert!(kept(&c).is_some());
        assert_eq!(look.button_rect(&c, id), first);
        // another size is measured anew
        let large = Look {
            multiplier: 2.0,
            ..Look::default()
        };
        assert!(large.button_rect(&c, id)[2] > first[2]);
    }

    #[test]
    fn a_fixed_button_reduces_the_caption_to_the_first_size_that_fits() {
        let mut look = Look {
            multiplier: 2.0,
            fixed_size: Some([80.0, 50.0]),
            ..Look::default()
        };
        assert_eq!(
            look.fitted_button_font_size(|size| [4.0 * size, size]),
            12.0
        );
        look.fixed_size = Some([120.0, 27.0]);
        assert_eq!(look.fitted_button_font_size(|size| [20.0, size]), 16.0);
        look.fixed_size = Some([120.0, 26.0]);
        assert_eq!(look.fitted_button_font_size(|size| [20.0, size]), 12.0);
        look.fixed_size = Some([30.0, 20.0]);
        assert_eq!(look.fitted_button_font_size(|size| [4.0 * size, size]), 6.0);
    }

    #[test]
    fn a_fraction_caption_sizes_a_button_in_both_dimensions() {
        let caption = geo_kernel::script::text::literal(r"$\frac{x}{y}$");
        let c = geo_kernel::script::load(&format!("b = Button({caption})")).unwrap();
        let id = c.id("b").unwrap();
        let look = Look::default();
        let formula = geo_kernel::kernel::control::latex_caption(c.button_caption(id)).unwrap();
        let measure = |size| {
            geo_latex::layout(
                formula,
                size,
                geo_latex::Style::Display,
                look.formula_face(),
            )
            .size()
        };
        let [w, h] = measure(12.0);
        let [_, _, width, height] = look.button_rect(&c, id);
        assert_eq!(width, (f64::from(w) + 20.0).trunc().max(24.0));
        assert_eq!(height, (f64::from(h) + 11.0).trunc().max(24.0));
        let fixed = Look {
            fixed_size: Some([100.0, height - 1.0]),
            ..look
        };
        assert!(fixed.fitted_button_font_size(measure) < 12.0);
    }

    /// The places `ChartPixels` recorded for boxes whose formulas have a
    /// declared size.
    #[test]
    fn input_boxes_are_where_the_reference_paints_and_hits_them() {
        const RECORDED: &str = include_str!("../../geo-app/tests/fixtures/chart_pixels.txt");
        const SIDE: f64 = 600.0;
        // the size declared for each file of the recording, in its order
        let mut sizes = [
            [20.0, 12.0],
            [20.0, 12.0],
            [60.0, 80.0],
            [260.0, 52.0],
            [0.0; 2],
        ]
        .iter();
        let view = geo_kernel::svg::View {
            xmin: -6.0,
            xmax: 6.0,
            ymin: -6.0,
            ymax: 6.0,
        };
        let t = crate::interact::ViewTransform::new(view, SIDE, SIDE);
        let mut boxes = 0;
        let mut found = Vec::new();
        for case in RECORDED
            .split("\nfile ")
            .filter(|case| case.contains("\nbox "))
        {
            let size = *sizes.next().unwrap();
            let mut lines = case.lines().map(str::trim_end);
            let name = lines.next().unwrap();
            let path = format!(
                "{}/../../golden/ggb/saved/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            let mut wb = crate::workbench::Workbench::default();
            wb.load_bytes(&std::fs::read(path).unwrap(), name).unwrap();
            let c = wb.construction();
            for line in lines {
                let words: Vec<&str> = line.split(' ').collect();
                let [what @ ("box" | "formula"), label, places @ ..] = words.as_slice() else {
                    continue;
                };
                boxes += 1;
                let want: Vec<f64> = places.iter().map(|v| v.parse().unwrap()).collect();
                let id = c.id(label).unwrap();
                let look = Look::of(c, None, id);
                let plain = look.screen_rect(c, id, &t);
                let (rect, at, _) = place_formula(plain, size, look.multiplier, SIDE);
                let got = if *what == "formula" {
                    at.to_vec()
                } else if c.symbolic_mode(id) {
                    let [x, y, w, h] = rect;
                    [x, y, x + w, y + h].map(|v| v.clamp(0.0, SIDE)).to_vec()
                } else {
                    let reach = crate::hit::Reach::square(1.0);
                    let hits =
                        |x: f64, y: f64| crate::hit::hit(c, id, &t, (x, y), 1.0, &reach).is_some();
                    let [x, y, w, h] = plain;
                    let (row, column) = (y + h / 2.0, (x + 5.0).max(0.0));
                    let pixels = |hit: &dyn Fn(f64) -> bool| {
                        let mut hit = (0..600).map(f64::from).filter(|&v| hit(v));
                        let first = hit.next().unwrap();
                        [first, hit.last().unwrap() + 1.0]
                    };
                    let [left, right] = pixels(&|x| hits(x, row));
                    let [top, bottom] = pixels(&|y| hits(column, y));
                    assert!(right - left <= w);
                    vec![left, top, right, bottom]
                };
                if got != want {
                    found.push(format!("{name} {line}: {got:?}"));
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
        assert_eq!(boxes, 73);
    }

    #[test]
    fn saved_fonts_alignment_and_fixed_sizes_shape_the_widgets() {
        let (c, field) = style_of(FILE, "field");
        let id = c.id("field").unwrap();
        let look = Look::of(&c, Some(&field), id);
        assert_eq!(look.multiplier, 2.0);
        assert!(!look.serif && look.bold && look.italic);
        assert_eq!(look.align, Align::Right);
        let [_, _, width, height] = look.input_box_rect(&c, id);
        // 16 * 2 * 10 * 0.81 and 32 * 1.22 + 10
        assert_eq!((width, height), (259.0, 49.0));
        assert_eq!(Look::of(&c, None, id), Look::default());

        let (c, button) = style_of(FILE, "b");
        let id = c.id("b").unwrap();
        let look = Look::of(&c, Some(&button), id);
        // the legacy size adds 4 to the application's 16
        assert_eq!(look.multiplier, 1.25);
        assert!(look.italic && !look.bold && !look.serif);
        assert_eq!(look.fixed_size, Some([120.0, 40.0]));
        assert_eq!(look.button_rect(&c, id)[2..], [120.0, 40.0]);

        // a later flag takes the fixed size back
        let (c, button) = style_of(FILE, "c");
        let id = c.id("c").unwrap();
        assert_eq!(Look::of(&c, Some(&button), id).fixed_size, None);
        assert_eq!(
            Look::of(&c, Some(&button), id).button_rect(&c, id),
            c.button_rect(id)
        );
    }

    /// What the properties window sets draws as a saved look, also after
    /// a snapshot.
    #[test]
    fn a_button_takes_the_font_and_fixed_size_the_window_set() {
        use crate::properties::Field::*;
        let mut wb = crate::workbench::Workbench::from_script("b = Button(\"Apply\")").unwrap();
        let labels = ["b".to_owned()];
        for (field, value) in [
            (ButtonFixedSize, "true"),
            (ButtonWidth, "120"),
            (ButtonHeight, "42"),
            (TextItalic, "true"),
            (TextSize, "125"),
        ] {
            wb.edit_property(&labels, field, value, None).unwrap();
        }
        let mut back = crate::workbench::Workbench::default();
        assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        for wb in [&wb, &back] {
            let c = wb.construction();
            let id = c.id("b").unwrap();
            let look = Look::of(c, wb.saved_style("b"), id);
            assert_eq!(look.multiplier, 1.25);
            assert!(look.italic && !look.bold && !look.serif);
            assert_eq!(look.fixed_size, Some([120.0, 42.0]));
            assert_eq!(look.button_rect(c, id)[2..], [120.0, 42.0]);
        }
    }

    /// `DrawInputBox.getPreferredWidth` and `getPreferredHeight` read the font
    /// size of the application, which a file brings along.
    #[test]
    fn an_input_box_follows_the_font_size_of_the_document() {
        let (c, _) = style_of(FILE, "field");
        let id = c.id("field").unwrap();
        let size = || {
            let [_, _, width, height] = Look::of(&c, None, id).input_box_rect(&c, id);
            [width, height]
        };
        let normal = size();
        let _format = crate::describe::in_format(crate::describe::Format {
            font_size: 32,
            ..Default::default()
        });
        assert_eq!((normal, size()), ([130.0, 30.0], [259.0, 49.0]));
    }
}

#[cfg(test)]
mod placement_tests {
    use super::*;
    use crate::{interact::ViewTransform, properties::Field::*, workbench::Workbench};
    use geo_kernel::svg::View;

    #[test]
    fn widgets_switch_between_world_and_screen_through_undo_and_reopening() {
        let mut wb =
            Workbench::from_script("a = 1\nb = Button(\"Go\")\nfield = $inputBox(a, _)").unwrap();
        let labels = ["b".to_owned(), "field".to_owned()];
        let view = View {
            xmin: -5.,
            xmax: 5.,
            ymin: -3.,
            ymax: 3.,
        };
        let t = ViewTransform::new(view, 500., 300.);
        let zoom = ViewTransform::new(view, 1000., 600.);
        for (f, v) in [(PositionX, "300"), (PositionY, "100"), (Absolute, "false")] {
            wb.edit_property(&labels, f, v, Some(&t)).unwrap();
        }
        let check = |doc: &Workbench, screen: bool| {
            let c = doc.construction();
            for label in &labels {
                let id = c.id(label).unwrap();
                assert_eq!(doc.property_value(id, Absolute), screen.to_string());
                assert_eq!(
                    doc.property_value(id, PositionX),
                    if screen { "300" } else { "1" }
                );
                assert_eq!(
                    doc.property_value(id, PositionY),
                    if screen { "100" } else { "1" }
                );
            }
        };
        check(&wb, false);
        assert!(wb.undo());
        check(&wb, true);
        assert!(wb.redo());
        let mut native = Workbench::default();
        native.restore_text(&wb.snapshot_text()).unwrap();
        let mut archive = Workbench::default();
        archive
            .load_bytes(&wb.export_ggb(None).unwrap(), "widgets.ggb")
            .unwrap();
        for mut doc in [wb, native, archive] {
            check(&doc, false);
            let c = doc.construction();
            for label in &labels {
                let id = c.id(label).unwrap();
                assert_eq!(screen_position(c, id, &t), [300., 100.]);
                assert_eq!(screen_position(c, id, &zoom), [600., 200.]);
                let look = Look::of(c, None, id);
                let [x, y, w, h] = look.screen_rect(c, id, &zoom);
                let center = (x + w / 2., y + h / 2.);
                let reach = crate::hit::Reach::square(1.);
                assert!(crate::hit::hit(c, id, &zoom, center, 1., &reach).is_some());
                assert!(crate::hit::hit(c, id, &t, center, 1., &reach).is_none());
            }
            doc.edit_property(&labels, Absolute, "true", Some(&zoom))
                .unwrap();
            for label in &labels {
                let id = doc.construction().id(label).unwrap();
                assert_eq!(doc.property_value(id, PositionX), "600");
                assert_eq!(doc.property_value(id, PositionY), "200");
                assert_eq!(screen_position(doc.construction(), id, &t), [600., 200.]);
            }
            doc.edit_property(&labels, PositionX, "325", Some(&t))
                .unwrap();
            let mut back = Workbench::default();
            back.load_bytes(&doc.export_ggb(None).unwrap(), "pixels.ggb")
                .unwrap();
            for label in &labels {
                let id = back.construction().id(label).unwrap();
                assert_eq!(
                    screen_position(back.construction(), id, &zoom),
                    [325., 200.]
                );
                back.run_line(&format!("SetCoords({label},120.9,45.1)"))
                    .unwrap();
                assert_eq!(screen_position(back.construction(), id, &zoom), [120., 45.]);
            }
        }
    }
}
