// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Drawable.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Traces: each drawing of a traced object stays below the objects until
//! the view or the document changes (`drawTrace` on the background image,
//! `updateBackgroundImage`). A trace is no part of the document.

use crate::draw::{self, Scene};
use crate::interact::ViewTransform;
use crate::theme;
use eframe::egui::epaint::{ClippedShape, Shape, Tessellator};
use eframe::egui::{Color32, Id as EguiId, LayerId, Mesh, Order, Painter, Rect, Stroke, TextureId};
use geo_app_core::app::App;
use geo_kernel::Id;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// The vertices and the drawings kept; the oldest go first.
const MAX_VERTICES: usize = 400_000;
const MAX_DRAWINGS: usize = 8192;

/// What a trace is drawn for; another one starts it again.
#[derive(Clone, PartialEq)]
struct Key {
    view: ViewTransform,
    rect: Rect,
    decor: (bool, bool),
    rebuilds: u64,
    erasures: u64,
    pixels_per_point: f32,
}

#[derive(Default)]
struct Traces {
    key: Option<Key>,
    last: Vec<ClippedShape>,
    drawings: VecDeque<Arc<Mesh>>,
    vertices: usize,
}

impl Traces {
    fn clear(&mut self) {
        *self = Traces::default();
    }

    fn add(&mut self, shapes: Vec<ClippedShape>, tessellator: &mut Tessellator) {
        if shapes == self.last {
            return;
        }
        // an object that did not move is not drawn over itself
        let same = self.last.len() == shapes.len();
        let pairs = || shapes.iter().zip(&self.last);
        let head = pairs().take_while(|(new, old)| new == old).count();
        let most = shapes.len().min(self.last.len()) - head;
        let tail = shapes.iter().rev().zip(self.last.iter().rev());
        let tail = tail.take(most).take_while(|(new, old)| new == old).count();
        let mut mesh = Mesh::default();
        for (k, shape) in shapes.iter().enumerate().skip(head) {
            let kept = k >= shapes.len() - tail || same && shape == &self.last[k];
            if !kept {
                add_shape(&shape.shape, tessellator, &mut mesh);
            }
        }
        self.last = shapes;
        let added = mesh.vertices.len();
        if mesh.is_empty() || added > MAX_VERTICES {
            return;
        }
        self.vertices += added;
        self.drawings.push_back(Arc::new(mesh));
        while self.vertices > MAX_VERTICES || self.drawings.len() > MAX_DRAWINGS {
            match self.drawings.pop_front() {
                Some(old) => self.vertices -= old.vertices.len(),
                None => break,
            }
        }
    }
}

/// The lines and fillings of a shape: labels, pictures and the ring of a
/// point leave no trace.
fn add_shape(shape: &Shape, tessellator: &mut Tessellator, out: &mut Mesh) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                add_shape(shape, tessellator, out);
            }
        }
        Shape::Circle(circle) => {
            let mut circle = *circle;
            let ring = theme::POINT_RING.gamma_multiply(f32::from(circle.fill.a()) / 255.0);
            if circle.fill != Color32::TRANSPARENT && circle.stroke.color == ring {
                circle.stroke = Stroke::NONE;
            }
            tessellator.tessellate_circle(circle, out);
        }
        Shape::Mesh(mesh) if mesh.texture_id == TextureId::default() => out.append_ref(mesh),
        Shape::Text(_) | Shape::Mesh(_) | Shape::Callback(_) => {}
        other => tessellator.tessellate_shape(other.clone(), out),
    }
}

fn traces(painter: &Painter) -> Arc<Mutex<Traces>> {
    let id = crate::views::cache_id(painter.ctx(), "geo_traces");
    painter.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Traces>>>(id)
            .clone()
    })
}

/// Draws the traces, below the objects.
pub(crate) fn paint(app: &App, painter: &Painter, rect: Rect, t: &ViewTransform) {
    let traces = traces(painter);
    let mut traces = traces.lock().unwrap_or_else(|e| e.into_inner());
    let key = Key {
        view: *t,
        rect,
        decor: (app.decor.grid, app.decor.axes),
        rebuilds: app.wb.rebuilds(),
        erasures: app.trace_erasures,
        pixels_per_point: painter.ctx().pixels_per_point(),
    };
    let moved = traces.key.as_ref() != Some(&key);
    let first = traces.key.is_none();
    if moved {
        traces.clear();
        traces.key = Some(key);
    }
    let any = app.wb.has_traces();
    // The plots of a moving view are old ones scaled, and the cache of the
    // curves must see the move in the drawing itself.
    if any && moved && !first {
        painter.ctx().request_repaint();
    } else if any {
        let shapes = drawing(app, painter, rect, t);
        // no shape keeps a place in the texture of the fonts
        let options = eframe::egui::epaint::TessellationOptions {
            prerasterized_discs: false,
            ..painter.ctx().tessellation_options(|o| *o)
        };
        let ppp = painter.ctx().pixels_per_point();
        traces.add(
            shapes,
            &mut Tessellator::new(ppp, options, [1, 1], Vec::new()),
        );
    }
    for mesh in &traces.drawings {
        painter.add(Shape::Mesh(mesh.clone()));
    }
}

/// The shapes of the traced objects as they are now, within the list
/// elements of one more frame.
fn drawing(app: &App, painter: &Painter, rect: Rect, t: &ViewTransform) -> Vec<ClippedShape> {
    let layer = LayerId::new(Order::Background, EguiId::unique("trace-probe"));
    let visible = |id: Id| app.wb.is_drawn(id) && app.wb.is_traced(id);
    // Trace history stores meshes so it can also repaint on the live canvas.
    let _detail = draw::raster_detail(false);
    // The reference copies its traces into a PDF file as the window shows them.
    let pdf = draw::PDF.replace(false);
    draw::paint_with_list_budget(
        &painter.clone().with_layer_id(layer),
        rect,
        app.wb.construction(),
        t,
        &Scene {
            visible: &visible,
            ghost: &|_| false,
            selected: None,
            also_selected: &[],
            hovered: None,
            palette: app.wb.palette(),
            cull: true,
            generation: app.wb.rebuilds(),
            label_offset: &|id| app.wb.label_offset(id),
            label_rects: None,
            text_rects: None,
            input_box_rects: None,
        },
        &mut geo_kernel::expr::MAX_FRAME_CANVAS_LIST_ITEMS.clone(),
    );
    draw::PDF.set(pdf);
    painter.ctx().graphics_mut(|graphics| {
        graphics.get_mut(layer).map_or_else(Vec::new, |list| {
            std::mem::take(list).all_entries().cloned().collect()
        })
    })
}

#[cfg(test)]
pub(crate) fn kept(ctx: &eframe::egui::Context) -> (usize, usize) {
    let painter = ctx.debug_painter();
    let traces = traces(&painter);
    let traces = traces.lock().unwrap();
    (traces.drawings.len(), traces.vertices)
}
