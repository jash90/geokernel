//! What the canvas keeps of the regions of Boolean functions between two
//! frames: the filled polygons and the borders, in the pixels of the area
//! they were made for.
//!
//! - a frame makes again what changed: the definition or a value it reads
//!   ([`Closure`]), the inverse filling, the axis display or the view;
//! - the drawings of one frame share [`FRAME_WORK`]. One that does not fit
//!   is made in a next frame, which is asked for; until then the old one is
//!   shown where the view puts it. A frame makes at least one, and those
//!   that wait longest go first;
//! - a picture and a trace are painted once, so they make every region.

use super::Scene;
use crate::curves::key::{Closure, Data};
use crate::curves::MAX_STALE_SCALE;
use crate::interact::ViewTransform;
use eframe::egui::{Context, Painter, Rect};
use geo_kernel::expr::work_done;
use geo_kernel::kernel::{Construction, Id};
use geo_kernel::plot::inequality::{axis, draw, planar_borders, Axis};
use geo_kernel::plot::{definitions, Frame, Path};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The evaluation work the drawings of one frame share.
const FRAME_WORK: u64 = 262_144;

/// What a drawing costs besides the evaluations it makes.
const DRAWING_WORK: u64 = 2_048;

/// Drawings not asked for in this many paintings of the view are dropped.
const KEEP_PASSES: u64 = 4;

/// A region in the pixels of `frame`.
pub(super) struct Drawing {
    pub frame: Frame,
    /// Convex polygons.
    pub fill: Vec<Path>,
    /// Paths, each with whether its comparison is strict.
    pub borders: Vec<(Path, bool)>,
    pub axis: Axis,
}

struct Entry {
    id: Id,
    /// The rebuilds and the replaced definitions `closure` was found after.
    generation: [u64; 2],
    closure: Closure,
    /// The definition and the values the drawing depends on.
    data: Data,
    /// The inverse filling and the axis display.
    style: [bool; 2],
    seen: u64,
    /// Whether `drawing` was made from `data` and `style`.
    current: bool,
    /// The first of the passes in a row that put it off.
    waits_since: Option<u64>,
    drawing: Option<Arc<Drawing>>,
}

#[derive(Default)]
struct Cache {
    passes: u64,
    entries: HashMap<String, Entry>,
}

/// The kept regions of the view that is being painted.
pub(super) struct Kept {
    cache: Arc<Mutex<Cache>>,
    ctx: Context,
    frame: Frame,
    generation: u64,
    pass: u64,
    /// Whether nothing may be put off.
    whole: bool,
    left: Cell<u64>,
    /// Since when the regions that go first wait.
    oldest: Option<u64>,
    /// How many of them this pass has not come to.
    ahead: Cell<usize>,
}

impl Kept {
    pub fn new(painter: &Painter, rect: Rect, t: &ViewTransform, scene: &Scene) -> Kept {
        let ctx = painter.ctx().clone();
        let id = crate::views::cache_id(&ctx, "geo_regions");
        let cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(id).clone());
        // Only a frame of the window gathers the places of the labels.
        let whole = scene.label_rects.is_none();
        let (pass, oldest, ahead) = {
            let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
            cache.passes += 1;
            let pass = cache.passes;
            cache.entries.retain(|_, e| e.seen + KEEP_PASSES >= pass);
            let waits = |e: &Entry| e.waits_since.filter(|_| e.seen + 1 == pass);
            let oldest = cache.entries.values().filter_map(waits).min();
            let first = |e: &&Entry| oldest.is_some() && waits(e) == oldest;
            (pass, oldest, cache.entries.values().filter(first).count())
        };
        Kept {
            cache,
            ctx,
            frame: Frame::fit(t.view(), f64::from(rect.width()), f64::from(rect.height())),
            generation: scene.generation,
            pass,
            whole,
            left: Cell::new(FRAME_WORK),
            oldest,
            ahead: Cell::new(ahead),
        }
    }

    /// The drawing of the region `id`, or of its intervals on the axis;
    /// `None` for one that was never made and has to wait.
    pub fn region(&self, c: &Construction, id: Id, on_axis: bool) -> Option<Arc<Drawing>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let cache = &mut *cache;
        let style = [inverse(c, id), on_axis];
        let generation = [self.generation, definitions(c)];
        let label = c.label(id);
        if !cache.entries.contains_key(label) {
            let closure = Closure::of(c, id);
            cache.entries.insert(
                label.to_owned(),
                Entry {
                    id,
                    generation,
                    data: closure.data(c),
                    closure,
                    style,
                    seen: self.pass,
                    current: false,
                    waits_since: None,
                    drawing: None,
                },
            );
        }
        let entry = cache.entries.get_mut(label)?;
        entry.seen = self.pass;
        if entry.id != id || entry.generation != generation {
            entry.id = id;
            entry.generation = generation;
            entry.closure = Closure::of(c, id);
        }
        let same = matches!(&entry.data, Data::Function(bits) if entry.closure.same(c, bits));
        if !same || entry.style != style {
            entry.data = entry.closure.data(c);
            entry.style = style;
            entry.current = false;
        }
        let since = entry.waits_since.take();
        let first = since.is_some() && since == self.oldest;
        if first {
            self.ahead.set(self.ahead.get().saturating_sub(1));
        }
        let done = entry.current
            && entry
                .drawing
                .as_ref()
                .is_some_and(|d| d.frame == self.frame);
        if done {
            return entry.drawing.clone();
        }
        let turn = self.left.get() > 0 && (first || self.ahead.get() == 0);
        if !(self.whole || turn) {
            entry.waits_since = since.or(Some(self.pass));
            self.ctx.request_repaint();
            return entry.drawing.clone().filter(|d| {
                let scale = (self.frame.scale() / d.frame.scale()) as f32;
                (1.0 / MAX_STALE_SCALE..=MAX_STALE_SCALE).contains(&scale)
            });
        }
        let before = work_done();
        let drawing = make(c, id, self.frame, on_axis);
        let work = work_done().saturating_sub(before) + DRAWING_WORK;
        self.left.set(self.left.get().saturating_sub(work));
        entry.current = true;
        entry.drawing = Some(Arc::new(drawing));
        entry.drawing.clone()
    }
}

fn make(c: &Construction, id: Id, frame: Frame, on_axis: bool) -> Drawing {
    let mut drawing = Drawing {
        frame,
        fill: Vec::new(),
        borders: Vec::new(),
        axis: Axis::default(),
    };
    if !on_axis {
        drawing.fill = draw(c, id, &frame).fill;
    }
    if c.line_inequality(id).is_some() {
        drawing.axis = axis(c, id, &frame);
    } else {
        drawing.borders = planar_borders(c, id, &frame);
    }
    drawing
}

/// Whether the area outside is filled, as `plot::inequality` reads it.
fn inverse(c: &Construction, id: Id) -> bool {
    let appearance = c.appearance(id);
    appearance
        .fill
        .as_ref()
        .and_then(|f| f.inverse)
        .or_else(|| appearance.saved_fill.as_ref()?.style.as_ref()?.inverse)
        .unwrap_or(false)
}
