//! How buttons and input boxes look: the saved font, alignment and the
//! fixed size of a button (`DrawButtonWidget`, `DrawInputBox`). No drawing
//! calls.

use geo_import::export::ObjectStyle;
use geo_kernel::kernel::control::BUTTON_FONT_SIZE;
use geo_kernel::kernel::{Construction, Id, Kind};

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
/// A hostile file must not ask for a font larger than the window.
const MAX_MULTIPLIER: f64 = 20.0;

/// Whether the list `id` is drawn as a drop-down list (`<comboBox
/// val="true"/>`): what the properties window set, else what the file saved.
pub fn is_drop_down(c: &Construction, id: Id) -> bool {
    c.kind(id) == Kind::List
        && crate::properties::file_tag(c, None, id, "comboBox", "val") == Some("true")
}

/// The horizontal alignment of the text of an input box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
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
            fixed_size: None,
        }
    }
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
        Look {
            multiplier,
            serif: font.is_some_and(|font| font.serif),
            bold: style & 1 != 0,
            italic: style & 2 != 0,
            align,
            fixed_size,
        }
    }

    /// The size of the text of an input box, in pixels.
    pub fn input_font_size(&self) -> f64 {
        APP_FONT_SIZE * self.multiplier
    }

    /// The size of the caption of a button, in pixels.
    pub fn button_font_size(&self) -> f64 {
        f64::from(BUTTON_FONT_SIZE) * self.multiplier
    }

    /// The field of the input box `id` in canvas pixels: the kernel's box
    /// for the default font, else `DrawInputBox.getPreferredWidth` and
    /// `getPreferredHeight` with the saved font after the larger caption.
    pub fn input_box_rect(&self, c: &Construction, id: Id) -> [f64; 4] {
        let rect = c.input_box_rect(id);
        if self.multiplier == 1.0 {
            return rect;
        }
        let style = c.input_box_style(id);
        let [x, y] = style.position.map(f64::from);
        let size = self.input_font_size();
        let caption = geo_latex::plain_width(
            c.input_box_caption(id),
            size as f32,
            geo_latex::Face::default(),
        );
        let width = (size * f64::from(style.length.clamp(1, 100)) * TF_WIDTH_FACTOR).round();
        let height = ((size * TF_HEIGHT_FACTOR).round() + TF_MARGIN_VERTICAL).max(MIN_HEIGHT);
        [x + f64::from(caption) + 2.0, y, width, height]
    }

    /// The place of the button `id` in canvas pixels: the saved size of a
    /// button with a fixed size, else the kernel's box for its caption in
    /// the saved font.
    pub fn button_rect(&self, c: &Construction, id: Id) -> [f64; 4] {
        let [x, y, width, height] = c.button_rect(id);
        if let Some([width, height]) = self.fixed_size {
            return [x, y, width.trunc(), height.trunc()];
        }
        if self.multiplier == 1.0 {
            return [x, y, width, height];
        }
        let caption = geo_latex::plain_width(
            c.button_caption(id),
            self.button_font_size() as f32,
            geo_latex::Face::default(),
        );
        let width = (f64::from(caption) + 22.0).max(36.0);
        [x, y, width, (height * self.multiplier).max(MIN_HEIGHT)]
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

    #[test]
    fn saved_fonts_alignment_and_fixed_sizes_shape_the_widgets() {
        let (c, field) = style_of(FILE, "field");
        let id = c.id("field").unwrap();
        let look = Look::of(&c, Some(&field), id);
        assert_eq!(look.multiplier, 2.0);
        assert!(look.serif && look.bold && look.italic);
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
}
