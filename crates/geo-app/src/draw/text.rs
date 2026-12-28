// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/AlignDrawText.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawText.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawDynamicCaption.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawInputBox.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/CanvasDrawable.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Canvas text layout is independent of the view and reused across pans.

use super::{label_font, Scene};
use crate::geom::ToCore;
use crate::interact::ViewTransform;
use crate::latex::{self, FormulaCache};
use eframe::egui::epaint::text::{Galley, LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use geo_kernel::kernel::text::TextPresentation;
use geo_kernel::{Construction, Id, Kind};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Cache {
    font_marker: Option<Arc<Galley>>,
    generation: u64,
    entries: HashMap<Id, Layout>,
}

pub(super) struct Layout {
    pub(super) galley: Arc<Galley>,
    size: f32,
    serif: bool,
    bold: bool,
    italic: bool,
    baseline: f32,
    first_height: f32,
}

#[cfg(test)]
thread_local! {
    static BUILT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn layouts_built() -> u64 {
    BUILT.with(std::cell::Cell::get)
}

impl Layout {
    pub(super) fn new(
        painter: &Painter,
        text: &str,
        size: f32,
        serif: bool,
        bold: bool,
        italic: bool,
    ) -> Self {
        #[cfg(test)]
        BUILT.with(|n| n.set(n.get() + 1));
        let font = crate::theme::canvas_font(size, serif, bold);
        let mut format = TextFormat::simple(font, Color32::PLACEHOLDER);
        format.italics = italic;
        format.line_height = Some((size * 1.5).trunc());
        let galley = painter.layout_job(LayoutJob::single_section(text.to_owned(), format));
        let (baseline, first_height) = galley.rows.first().map_or((0.0, 0.0), |row| {
            let baseline = row.pos.y + row.glyphs.first().map_or(row.height(), |g| g.pos.y);
            (baseline, row.height())
        });
        Self {
            galley,
            size,
            serif,
            bold,
            italic,
            baseline,
            first_height,
        }
    }

    pub(super) fn at(&self, anchor: Pos2, style: TextPresentation) -> Pos2 {
        Pos2::from(style.aligned_top_left(
            [anchor.x, anchor.y],
            self.galley.size().into(),
            self.first_height,
            self.baseline,
        ))
    }
}

fn position(c: &Construction, style: TextPresentation, t: &ViewTransform) -> Option<(f64, f64)> {
    style.pixel_anchor(c, |x, y| t.world_to_screen(x, y))
}

pub(super) fn paint(
    painter: &Painter,
    rect: Rect,
    c: &Construction,
    t: &ViewTransform,
    texts: impl Iterator<Item = Id>,
    color: impl Fn(Id) -> Color32,
    scene: &Scene<'_>,
) {
    let cache = painter.ctx().data_mut(|data| {
        let id = eframe::egui::Id::unique("geo_text_layouts");
        data.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(id)
            .clone()
    });
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    // The font cache memoizes this request. A new galley means that the
    // pixel scale or font cache changed, so old atlas coordinates may be stale.
    let marker = painter.layout_no_wrap(
        String::new(),
        FontId::proportional(label_font()),
        Color32::PLACEHOLDER,
    );
    if cache.generation != scene.generation
        || cache
            .font_marker
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &marker))
    {
        cache.generation = scene.generation;
        cache.font_marker = Some(marker);
        cache.entries.clear();
    }
    let mut text_rects = scene.text_rects.map(|r| r.borrow_mut());
    let mut formulas = None;
    for id in texts {
        let kind = c.kind(id);
        let widget = matches!(kind, Kind::Boolean | Kind::InputBox);
        if widget && !c.drawing_style(id).show_label {
            continue;
        }
        let saved = scene.palette.imported_style(id);
        let source = if widget {
            geo_app_core::style::dynamic_caption(c, saved, id).and_then(|name| c.id(name))
        } else {
            Some(id)
        };
        if kind == Kind::InputBox && source.is_none() {
            if scene.palette.dynamic_caption(id).is_some() {
                continue; // blank chooser entry
            }
            let caption = c.input_box_caption(id);
            let [x, y] = geo_app_core::widget::screen_position(c, id, t).map(|v| v as f32);
            if caption.is_empty() || x > rect.width() || y > rect.height() || y < -30.0 {
                continue;
            }
            // `DrawInputBox`: the caption is in the label font of the saved
            // size (`setLabelFontSize`) and sits in the middle of the field
            let look = geo_app_core::widget::Look::of(c, scene.palette.imported_style(id), id);
            let size = label_font() * look.multiplier as f32;
            let height = look.input_box_rect(c, id)[3] as f32;
            let entry = cache
                .entries
                .entry(id)
                .or_insert_with(|| Layout::new(painter, caption, size, false, false, false));
            if entry.galley.text() != caption
                || entry.size != size
                || entry.bold
                || entry.italic
                || entry.serif
            {
                *entry = Layout::new(painter, caption, size, false, false, false);
            }
            let at =
                rect.min + eframe::egui::vec2(x, y + height / 2.0 - entry.galley.size().y / 2.0);
            let color = if super::widget::is_disabled(c, &scene.palette, id, color(id)) {
                super::widget::NEUTRAL_500
            } else {
                color(id)
            };
            painter.galley(at, entry.galley.clone(), color);
            continue;
        }
        let Some(source) = source else {
            continue;
        };
        let Some((text, mut style)) = c
            .text(source)
            .filter(|text| !text.is_empty())
            .zip(c.text_presentation(source))
        else {
            continue;
        };
        // DrawDynamicCaption copies the text's face and colour even for
        // a hidden source, but replaces its position and the input-box size.
        let anchor = match kind {
            Kind::InputBox => {
                let look = geo_app_core::widget::Look::of(c, saved, id);
                style.size = look.multiplier;
                let [x, y, _, h] = look.screen_rect(c, id, t);
                Pos2::new(x as f32 - 2.0, y as f32 + (h as f32 / 2.0).floor())
            }
            Kind::Boolean => {
                use geo_kernel::kernel::control::{CHECKBOX_INSET, CHECKBOX_SIZE};
                let Some((x, y)) = c.checkbox_position(id) else {
                    continue;
                };
                let margin = if style.latex { 5.0 } else { 9.0 };
                Pos2::new(
                    (x + CHECKBOX_INSET + CHECKBOX_SIZE + margin) as f32,
                    (y + CHECKBOX_INSET + CHECKBOX_SIZE / 2.0) as f32,
                )
            }
            _ => {
                let Some((x, y)) = position(c, style, t) else {
                    continue;
                };
                Pos2::new(x as f32, y as f32)
            }
        };
        // An unaligned or right-aligned text extends right from its anchor.
        // A left-aligned text ends one pixel to the right of its anchor.
        if !anchor.is_finite()
            || !widget
                && match style.horizontal {
                    Some(-1) => anchor.x + 1.0 < 0.0,
                    Some(0) => false,
                    _ => anchor.x > rect.width(),
                }
        {
            continue;
        }
        let size = style.drawing_size(label_font());
        let (at, size, plain, formula) = if style.latex {
            let cache = formulas.get_or_insert_with(|| FormulaCache::new(painter));
            let formula = cache.get(
                painter,
                text,
                size,
                geo_latex::Style::Display,
                latex::face(style),
            );
            let at = if widget {
                let width = if kind == Kind::InputBox {
                    formula.size.x
                } else {
                    0.0
                };
                let height = formula.size.y.max(1.5 * size);
                Pos2::new(anchor.x - width, anchor.y - (height / 2.0).floor())
            } else {
                Pos2::from(style.aligned_top_left(
                    [anchor.x, anchor.y],
                    formula.size.into(),
                    0.0,
                    0.0,
                ))
            };
            (at, formula.size, None, Some(formula))
        } else {
            let entry = cache.entries.entry(id).or_insert_with(|| {
                Layout::new(painter, text, size, style.serif, style.bold, style.italic)
            });
            if entry.size != size
                || entry.serif != style.serif
                || entry.bold != style.bold
                || entry.italic != style.italic
                || entry.galley.text() != text
            {
                *entry = Layout::new(painter, text, size, style.serif, style.bold, style.italic);
            }
            let at = match kind {
                Kind::InputBox => Pos2::new(
                    anchor.x - entry.galley.size().x,
                    anchor.y + (size * 0.4).trunc() - entry.baseline,
                ),
                Kind::Boolean => Pos2::new(
                    anchor.x,
                    anchor.y + (entry.galley.mesh_bounds.height() / 2.0).floor() - entry.baseline,
                ),
                _ => entry.at(anchor, style),
            };
            (at, entry.galley.size(), Some(&entry.galley), None)
        };
        let at = rect.min + at.to_vec2();
        let bounds = Rect::from_min_size(at, size);
        if rect.intersects(bounds) {
            if let Some(text_rects) = &mut text_rects {
                let hit = if kind == Kind::Boolean {
                    // DrawBoolean.updateLabel includes the gap between box
                    // and caption, with the same height as the checkbox.
                    use geo_kernel::kernel::control::CHECKBOX_HIT_SIZE;
                    let (x, y) = c.checkbox_position(id).unwrap();
                    let extent = CHECKBOX_HIT_SIZE as f32;
                    Rect::from_min_size(
                        Pos2::new(x as f32, y as f32),
                        eframe::egui::vec2(extent + size.x, extent),
                    )
                } else {
                    bounds.translate(-rect.min.to_vec2())
                };
                text_rects.push((id, hit.core()));
            }
            let color = color(source);
            if let Some([r, g, b, a]) = scene.palette.text_background(source) {
                painter.rect_filled(bounds, 0.0, Color32::from_rgba_unmultiplied(r, g, b, a));
            }
            if let Some(formula) = formula {
                formula.paint(painter, at, color);
            } else if let Some(galley) = plain {
                painter.galley(at, galley.clone(), color);
            }
            let strong = scene.is_selected(id);
            if strong || scene.hovered == Some(id) {
                paint_highlight(painter, bounds, color, strong);
            }
        }
    }
}

/// The frame of a selected text (`strong`), or of one under the pointer.
pub(super) fn paint_highlight(painter: &Painter, bounds: Rect, color: Color32, strong: bool) {
    painter.rect_stroke(
        bounds.expand(2.0),
        3.0,
        Stroke::new(1.5, color.gamma_multiply(if strong { 0.75 } else { 0.35 })),
        StrokeKind::Outside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_kernel::kernel::text::TextPosition;
    use geo_kernel::svg::View;

    #[test]
    fn dynamic_captions_use_the_source_face_and_the_widget_anchor() {
        use super::super::painting_tests::{frame, load, transform};
        use eframe::egui::Shape;

        let wb = load(
            br#"<geogebra format="5.0"><construction>
            <expression label="note" exp="&quot;Dynamic&quot;"/>
            <element type="text" label="note">
              <show object="false" label="false"/>
              <font serif="true" sizeM="2" style="3"/>
              <objColor r="30" g="80" b="160" alpha="0"/>
            </element>
            <element type="boolean" label="check">
              <value val="true"/><show object="true" label="true"/>
              <labelOffset x="50" y="100"/><caption val="Static"/>
              <dynamicCaption val="note"/>
            </element>
            <element type="numeric" label="a"><value val="7"/></element>
            <command name="InputBox"><input a0="a"/><output a0="field"/></command>
            <element type="textfield" label="field">
              <show object="true" label="true"/><caption val="Static"/>
              <font serif="false" sizeM="1.5" style="0"/>
              <labelOffset x="300" y="200"/><length val="10"/>
              <dynamicCaption val="note"/>
            </element>
        </construction></geogebra>"#,
        );
        let c = wb.construction();
        assert_eq!(
            geo_app_core::hit::hit(
                c,
                c.id("field").unwrap(),
                &transform(),
                (303.0, 205.0),
                3.0,
                &geo_app_core::hit::Reach::square(3.0),
            ),
            Some(geo_app_core::hit::HitType::Filling)
        );
        let shapes = frame(&wb);
        let mut captions = Vec::new();
        for shape in &shapes {
            if let Shape::Text(t) = shape {
                assert_ne!(t.galley.text(), "Static");
                if t.galley.text() == "Dynamic" {
                    let format = &t.galley.job.sections[0].format;
                    assert!(format.italics);
                    assert_eq!(t.fallback_color, Color32::from_rgb(30, 80, 160));
                    captions.push((Rect::from_min_size(t.pos, t.galley.size()), &format.font_id));
                }
            }
        }
        captions.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
        assert_eq!(captions.len(), 2);
        let [(check, check_font), (input, input_font)] = captions[..] else {
            unreachable!()
        };
        assert_eq!(
            *check_font,
            crate::theme::canvas_font(2.0 * label_font(), true, true)
        );
        assert_eq!(
            *input_font,
            crate::theme::canvas_font(1.5 * label_font(), true, true)
        );
        assert_eq!(check.left(), 50.0 + 5.0 + 26.0 + 9.0);
        assert!(check.y_range().contains(118.0));
        assert!((input.right() - 300.0).abs() < 0.01);
        assert!(shapes.iter().any(|s| matches!(s, Shape::Rect(r)
            if r.rect.left() == 302.0 && r.rect.top() == 200.0 && input.y_range().contains(r.rect.center().y))));
    }

    #[test]
    fn text_canvas_projects_to_integer_pixels_before_offsets() {
        // The fractional origin and the point from the Java text-canvas case.
        let t = ViewTransform::new(
            View {
                xmin: -200.75 / 50.0,
                xmax: (800.0 - 200.75) / 50.0,
                ymin: (180.75 - 600.0) / 50.0,
                ymax: 180.75 / 50.0,
            },
            800.0,
            600.0,
        );
        let c = geo_kernel::script::load("A = (1.016, 0.984)\n").unwrap();
        let mut style = TextPresentation::default();
        assert_eq!(position(&c, style, &t), Some((200.0, 180.0)));
        style.position = TextPosition::Point(c.id("A").unwrap());
        assert_eq!(position(&c, style, &t), Some((252.0, 132.0)));
        style.position = TextPosition::World { x: 1.016, y: 0.984 };
        style.offset = [2, -3];
        assert_eq!(position(&c, style, &t), Some((254.0, 129.0)));
        style.position = TextPosition::Screen {
            x: 200.75,
            y: 180.75,
        };
        assert_eq!(position(&c, style, &t), Some((200.0, 180.0)));
    }
}
