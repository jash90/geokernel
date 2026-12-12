// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/ConstructionDefaults.java
//   source/shared/common/src/main/java/org/geogebra/common/main/GeoGebraColorConstants.java
//   source/web/web/src/main/java/org/geogebra/web/full/main/embed/CalcEmbedElement.java (the accent colour)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Colours, sizes and the global egui style: a light theme modelled on the
//! classic desktop look of the reference application.

use crate::geom::rgba;
use eframe::egui::{self, Color32, FontFamily, FontId, TextStyle};
use geo_app_core::palette;
use std::sync::Arc;

/// The purple accent, 0x6557d2 as in `CalcEmbedElement.java`.
pub const ACCENT: Color32 = Color32::from_rgb(0x65, 0x57, 0xd2);
pub const WHITE: Color32 = Color32::WHITE;
pub const TEXT: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1f);
pub const MUTED: Color32 = Color32::from_rgb(0x80, 0x80, 0x80);
pub const ERROR: Color32 = Color32::from_rgb(0xd9, 0x30, 0x25);

/// The toolbar's and the splitter's background.
pub const TOOLBAR_BG: Color32 = Color32::from_rgb(0xf7, 0xf7, 0xf7);
pub const BORDER: Color32 = Color32::from_rgb(0xd7, 0xd7, 0xd7);
pub const SEPARATOR: Color32 = Color32::from_rgb(0xe3, 0xe3, 0xe3);
/// The border of the active tool group.
pub const TOOL_ACTIVE: Color32 = Color32::from_rgb(0x56, 0x57, 0xf8);
pub const ICON: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
pub const ICON_DISABLED: Color32 = Color32::from_rgb(0xc8, 0xc8, 0xc8);
pub const HOVER_ROW: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf2);
pub const SELECTED_ROW: Color32 = Color32::from_rgb(0xe9, 0xe7, 0xfb);

pub const GRID_MINOR: Color32 = Color32::from_rgb(0xea, 0xea, 0xec);
pub const GRID_MAJOR: Color32 = Color32::from_rgb(0xab, 0xaa, 0xb1);
pub const AXIS: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1c);
pub const TICK_TEXT: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1c);

/// Default object colours.
pub const FREE_POINT: Color32 = rgba(palette::FREE_POINT);
pub const POINT_RING: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1f);
pub const CURVE: Color32 = rgba(palette::CURVE);
pub const POLYGON: Color32 = rgba(palette::POLYGON);
/// The Function Inspector's objects (`DISPLAY_GEO_COLOR`), its extremes
/// (`darker()`) and the points of its table (`DARK_GRAY`).
pub const INSPECTOR: Color32 = Color32::RED;
pub const INSPECTOR_EXTREMUM: Color32 = Color32::from_rgb(178, 0, 0);
pub const INSPECTOR_TABLE: Color32 = Color32::from_rgb(64, 64, 64);

pub const KEYBOARD_BG: Color32 = Color32::from_rgb(0xf1, 0xf0, 0xf5);
pub const KEY_TAB_ACTIVE: Color32 = Color32::from_rgb(0x98, 0x8c, 0xf7);

pub const MARKER_CELL: f32 = 57.0;

/// The size of the texts of the window.
const BODY: f32 = 16.0;

fn text_sizes(ctx: &egui::Context, body: f32) {
    ctx.all_styles_mut(|style| {
        for (text, size) in [
            (TextStyle::Body, BODY),
            (TextStyle::Button, 15.0),
            (TextStyle::Small, 11.0),
        ] {
            let font = FontId::new(size * body / BODY, FontFamily::Proportional);
            style.text_styles.insert(text, font);
        }
    });
}

/// The size of the texts of the interface the option gives, `None` while
/// it is the theme's.
pub(crate) fn gui_font_size(ctx: &egui::Context) -> Option<f32> {
    ctx.data(|data| data.get_temp::<f32>(egui::Id::unique("gui_font_size")))
}

/// Gives the menus and the dialogs the size the program's option says
/// (`AppD.setGUIFontSize`); `None` is the size of the theme.
pub(crate) fn follow_font_size(ctx: &egui::Context, body: Option<f32>) {
    let id = egui::Id::unique("gui_font_size");
    let now = ctx.data(|data| data.get_temp::<f32>(id));
    if now != body {
        text_sizes(ctx, body.unwrap_or(BODY));
        ctx.data_mut(|data| match body {
            Some(size) => {
                data.insert_temp(id, size);
            }
            None => data.remove::<f32>(id),
        });
    }
}

/// Installs the light theme and the text sizes.
/// The fonts of egui, with the monospace face last in the proportional
/// family for the signs no other face has, such as the double prime.
pub fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.push("Hack".to_owned());
        family.push("DejaVu Serif".to_owned());
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, data) in [
        ("DejaVu Serif", geo_latex::SERIF),
        ("DejaVu Serif Bold", geo_latex::SERIF_BOLD),
        ("DejaVu Sans Bold", geo_latex::SANS_BOLD),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(egui::FontData::from_static(data)));
        fonts.families.insert(
            FontFamily::Name(name.into()),
            std::iter::once(name.to_owned())
                .chain(fallback.iter().filter(|font| *font != name).cloned())
                .collect(),
        );
    }
    fonts
}

pub(crate) fn canvas_font(size: f32, serif: bool, bold: bool) -> FontId {
    let name = match (serif, bold) {
        (true, false) => "DejaVu Serif",
        (true, true) => "DejaVu Serif Bold",
        (false, true) => "DejaVu Sans Bold",
        (false, false) => return FontId::proportional(size),
    };
    FontId::new(size, FontFamily::Name(name.into()))
}

pub(crate) fn fill_symbol_font(ctx: &egui::Context, size: f32, symbol: char) -> FontId {
    let standard = FontId::proportional(size);
    if ctx.fonts_mut(|fonts| fonts.has_glyph(&standard, symbol)) {
        standard
    } else {
        canvas_font(size, false, true)
    }
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::ThemePreference::Light);
    let mut v = egui::Visuals::light();
    v.panel_fill = WHITE;
    v.window_fill = WHITE;
    v.extreme_bg_color = WHITE;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    v.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, SEPARATOR);
    v.widgets.hovered.weak_bg_fill = HOVER_ROW;
    v.widgets.hovered.bg_fill = HOVER_ROW;
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    text_sizes(ctx, BODY);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        // The fade takes its colour from the parent, which our regions do not set.
        style.spacing.scroll.fade.strength = 0.0;
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::{self, epaint::text::Fonts, FontId};

    #[test]
    fn the_fonts_have_the_signs_of_angles() {
        let size = FontId::proportional(16.0);
        let mut plain = Fonts::new(Default::default(), egui::FontDefinitions::default());
        assert!(!plain.has_glyph(&size, '\u{2033}'));
        let mut fonts = Fonts::new(Default::default(), super::fonts());
        for sign in ['°', '\'', '\u{2032}', '\u{2033}'] {
            assert!(fonts.has_glyph(&size, sign), "{sign}");
        }
    }
}
