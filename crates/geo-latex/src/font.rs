use std::sync::OnceLock;

use skrifa::instance::{LocationRef, Size};
use skrifa::raw::tables::kern::SubtableKind;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::Face;

fn fonts() -> &'static [FontRef<'static>; 5] {
    static FONTS: OnceLock<[FontRef<'static>; 5]> = OnceLock::new();
    FONTS.get_or_init(|| {
        [
            epaint_default_fonts::UBUNTU_LIGHT,
            epaint_default_fonts::HACK_REGULAR,
            crate::SERIF,
            crate::SERIF_BOLD,
            crate::SANS_BOLD,
        ]
        .map(|data| FontRef::new(data).expect("valid bundled font"))
    })
}

/// Some variant shapes have no cmap entry in either bundled text face.
pub(crate) fn bundled_symbol(ch: char) -> char {
    match ch {
        'ϑ' => 'θ',
        'ϕ' => 'φ',
        'ϖ' => 'π',
        'ϰ' => 'κ',
        'ϱ' => 'ρ',
        'ϵ' => 'ε',
        '∖' => '\\',
        '∥' => '‖',
        _ => ch,
    }
}

pub(crate) fn has_symbol(ch: char) -> bool {
    fonts()
        .iter()
        .any(|font| font.charmap().map(bundled_symbol(ch)).is_some())
}

pub(crate) fn drawn_symbol(ch: char) -> bool {
    matches!(ch, 'ℏ' | '⊥' | '⋮' | '⋱')
}

pub(crate) fn glyph(c: char, face: Face) -> (&'static FontRef<'static>, GlyphId) {
    let c = bundled_symbol(c);
    let fonts = fonts();
    let order = if face.monospace {
        [1, 0, 2, 4]
    } else {
        [0, 1, 2, 4]
    };
    order
        .into_iter()
        .find_map(|i| fonts[i].charmap().map(c).map(|id| (&fonts[i], id)))
        .unwrap_or_else(|| {
            (
                &fonts[0],
                fonts[0].charmap().map('□').unwrap_or(GlyphId::NOTDEF),
            )
        })
}

pub(crate) fn advance(font: &FontRef<'_>, id: GlyphId, size: f32) -> f32 {
    font.glyph_metrics(Size::new(size), LocationRef::default())
        .advance_width(id)
        .unwrap_or(0.55 * size)
}

pub(crate) fn kern(left: char, right: char, size: f32, face: Face) -> f32 {
    let (left_font, left) = glyph(left, face);
    let (right_font, right) = glyph(right, face);
    if !std::ptr::eq(left_font, right_font) {
        return 0.0;
    }
    let units = left_font.head().map_or(1000, |head| head.units_per_em());
    kerning(left_font, left, right, size / f32::from(units.max(1)))
}

pub(crate) fn measure(text: &str, size: f32, face: Face) -> (f32, f32, f32) {
    let mut width = 0.0;
    let mut height = 0.0_f32;
    let mut depth = 0.0_f32;
    let mut last = None;
    for c in text.chars() {
        let (font, id) = glyph(c, face);
        let metrics = font.glyph_metrics(Size::new(size), LocationRef::default());
        if let Some(old) = last {
            width += kern(old, c, size, face);
        }
        width += metrics.advance_width(id).unwrap_or(0.55 * size);
        if let Some(bounds) = metrics.bounds(id) {
            height = height.max(bounds.y_max);
            depth = depth.max(-bounds.y_min);
        }
        last = Some(c);
    }
    // Keep space for the baseline even in an empty run.
    let slant = if face.italic { 0.15 * height } else { 0.0 };
    let bold = if face.bold { 0.035 * size } else { 0.0 };
    (width + slant + bold, height, depth)
}

fn kerning(font: &FontRef<'_>, left: GlyphId, right: GlyphId, scale: f32) -> f32 {
    let Ok(kern) = font.kern() else {
        return 0.0;
    };
    let units: i32 = kern
        .subtables()
        .flatten()
        .filter(|table| !table.is_vertical() && !table.is_cross_stream())
        .filter_map(|table| match table.kind().ok()? {
            SubtableKind::Format0(table) => table.kerning(left, right),
            SubtableKind::Format2(table) => table.kerning(left, right),
            SubtableKind::Format3(table) => table.kerning(left, right),
            _ => None,
        })
        .sum();
    units as f32 * scale
}

pub(crate) fn plain_width(
    text: &str,
    size: f32,
    serif: bool,
    bold: bool,
    italic: bool,
) -> (f32, usize) {
    let fonts = fonts();
    let primary = match (serif, bold) {
        (true, false) => 2,
        (true, true) => 3,
        (false, true) => 4,
        (false, false) => 0,
    };
    let order = [primary, 0, 1, 2];
    let location = LocationRef::default();
    let metrics = fonts
        .each_ref()
        .map(|font| font.glyph_metrics(Size::new(size), location));
    let scales = fonts.each_ref().map(|font| {
        let units = font.head().map_or(1000, |head| head.units_per_em());
        size / f32::from(units.max(1))
    });
    let text = text.strip_suffix('\n').unwrap_or(text);
    let mut width = 0.0_f32;
    let mut lines = 0;
    for line in text.split('\n') {
        lines += 1;
        let mut advance = 0.0;
        let mut ink_right = 0.0_f32;
        let mut previous = None;
        for c in line.chars() {
            let (i, glyph) = order
                .into_iter()
                .find_map(|i| fonts[i].charmap().map(c).map(|id| (i, id)))
                .unwrap_or((primary, GlyphId::NOTDEF));
            if let Some((old_i, old_glyph)) = previous {
                if old_i == i {
                    advance += kerning(&fonts[i], old_glyph, glyph, scales[i]);
                }
            }
            if let Some(bounds) = metrics[i].bounds(glyph) {
                let slant = if italic { 0.15 * bounds.y_max } else { 0.0 };
                ink_right = ink_right.max(advance + bounds.x_max + slant);
            }
            advance += metrics[i].advance_width(glyph).unwrap_or_default();
            previous = Some((i, glyph));
        }
        width = width.max(advance.max(ink_right));
    }
    (width, lines)
}
