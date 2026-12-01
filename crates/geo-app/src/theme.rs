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
pub fn apply(ctx: &egui::Context) {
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
