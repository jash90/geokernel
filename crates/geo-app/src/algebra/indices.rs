use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Pos2};
use std::collections::HashMap;
use std::sync::Arc;

type Galley = egui::epaint::Galley;

#[derive(Clone, Default)]
struct IndexLayouts {
    pass: Option<u64>,
    marker: Option<Arc<Galley>>,
    by_size: HashMap<u32, HashMap<Box<str>, Arc<Galley>>>,
    len: usize,
}

fn indexed_galley(painter: &egui::Painter, text: &str, size: f32) -> Arc<Galley> {
    // The working set of the visible rows is small. Keep their layouts,
    // including the rows just outside the viewport after a short scroll.
    if text.len() > 256 {
        return layout_indices(painter, text, size);
    }
    let ctx = painter.ctx();
    let pass = ctx.cumulative_pass_nr();
    let id = egui::Id::unique("algebra_index_layouts");
    let new_pass =
        ctx.data_mut(|d| d.get_temp_mut_or_default::<IndexLayouts>(id).pass != Some(pass));
    if new_pass {
        let marker = painter.layout_no_wrap(
            String::new(),
            FontId::proportional(16.0),
            Color32::PLACEHOLDER,
        );
        ctx.data_mut(|data| {
            let cache = data.get_temp_mut_or_default::<IndexLayouts>(id);
            if cache
                .marker
                .as_ref()
                .is_none_or(|old| !Arc::ptr_eq(old, &marker))
            {
                cache.by_size.clear();
                cache.len = 0;
            }
            cache.marker = Some(marker);
            cache.pass = Some(pass);
        });
    }

    let size_key = size.to_bits();
    if let Some(galley) = ctx.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<IndexLayouts>(id);
        cache.by_size.get(&size_key)?.get(text).cloned()
    }) {
        return galley;
    }
    let galley = layout_indices(painter, text, size);
    ctx.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<IndexLayouts>(id);
        if cache.len == 256 {
            cache.by_size.clear();
            cache.len = 0;
        }
        cache
            .by_size
            .entry(size_key)
            .or_default()
            .insert(text.into(), galley.clone());
        cache.len += 1;
    });
    galley
}

/// The desktop IndexHTMLBuilder lowers the index of a label. Keep the
/// original spelling in the editor and lay out the index only for painting.
pub(super) fn paint_indexed(painter: &egui::Painter, at: Pos2, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return at.x;
    }
    if !text.contains('_') {
        return painter
            .text(
                at,
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(size),
                theme::TEXT,
            )
            .right();
    }
    let galley = indexed_galley(painter, text, size);
    let rect = Align2::LEFT_CENTER.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, theme::TEXT);
    rect.right()
}

/// The font's subscript digits use one shaped run for an ordinary numbered
/// label. Indices with letters use the smaller, lowered runs below.
fn numeric_indices(text: &str) -> Option<String> {
    const DIGITS: [char; 10] = ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'];
    let mut parts = text.split('_');
    let mut rendered = String::with_capacity(text.len());
    rendered.push_str(parts.next()?);
    for part in parts {
        let (digits, suffix) = match part.strip_prefix('{') {
            Some(braced) => braced.split_once('}')?,
            None if part.starts_with(|ch: char| ch.is_ascii_digit()) => part.split_at(1),
            None => return None,
        };
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        rendered.extend(digits.bytes().map(|byte| DIGITS[usize::from(byte - b'0')]));
        rendered.push_str(suffix);
    }
    Some(rendered)
}

fn layout_indices(painter: &egui::Painter, text: &str, size: f32) -> Arc<Galley> {
    if let Some(numbered) = numeric_indices(text) {
        return painter.layout_no_wrap(numbered, FontId::proportional(size), theme::TEXT);
    }
    // One galley keeps the row's glyphs in a single paint primitive.
    let mut job = egui::text::LayoutJob {
        text: String::with_capacity(text.len()),
        first_row_min_height: size * 1.24,
        ..Default::default()
    };
    let mut run = |text: &str, depth| {
        if !text.is_empty() {
            let (font_id, valign) = if depth == 0 {
                (FontId::proportional(size), egui::Align::TOP)
            } else {
                (FontId::proportional(size * 0.8), egui::Align::BOTTOM)
            };
            job.append(
                text,
                0.0,
                egui::TextFormat {
                    font_id,
                    color: theme::TEXT,
                    valign,
                    ..Default::default()
                },
            );
        }
    };
    let mut start = 0;
    let mut depth = 0;
    let mut chars = text.char_indices();
    while let Some((at, ch)) = chars.next() {
        match ch {
            '_' => {
                let Some((next, index)) = chars.next() else {
                    break;
                };
                if !index.is_alphanumeric() && index != '{' {
                    continue;
                }
                run(&text[start..at], depth);
                start = next + index.len_utf8();
                if index == '{' {
                    depth += 1;
                } else {
                    run(&text[next..start], depth + 1);
                }
            }
            '}' if depth > 0 => {
                run(&text[start..at], depth);
                depth -= 1;
                start = at + 1;
            }
            _ => {}
        }
    }
    run(&text[start..], depth);
    painter.layout_job(job)
}
