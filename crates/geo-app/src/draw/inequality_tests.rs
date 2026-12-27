//! Every inequality of the view is painted, in the window over a few frames
//! and in a picture at once, and a kept region follows every change.

use super::painting_tests::load;
use super::*;
use crate::app::App;
use crate::gif_export::{self, ViewRenderer};
use crate::headless;
use crate::view::Camera;
use crate::workbench::Workbench;
use eframe::egui::Context;
use geo_app_core::properties::Field;

struct Window {
    ctx: Context,
    app: App,
    time: f64,
}

impl Window {
    fn new(wb: Workbench) -> Window {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut window = Window {
            ctx,
            app: App::new(wb, None),
            time: 0.0,
        };
        // The first frame takes the view of the document.
        window.frame();
        window.app.camera = Some(Camera::STANDARD);
        window.app.decor.axes = false;
        window.app.decor.grid = false;
        window
    }

    /// The shapes of the settled window without anything it kept.
    fn afresh(&mut self) -> Vec<Shape> {
        self.ctx.data_mut(|d| d.clear());
        self.settled()
    }

    /// The shapes of one frame and whether it asks for another at once.
    fn frame(&mut self) -> (Vec<Shape>, bool) {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0));
        let input = headless::raw_input(screen, self.time, 1.0 / 60.0, Vec::new());
        self.time += 1.0 / 60.0;
        let (mut out, _) = headless::run(&self.ctx, &mut self.app, input, crate::app::show);
        out.textures_delta.clear();
        let again = headless::repaint(&out) == headless::Repaint::Immediate;
        let shapes = out.shapes.into_iter().map(|shape| shape.shape).collect();
        (shapes, again)
    }

    /// The shapes once the window asks for no more frames.
    fn settled(&mut self) -> Vec<Shape> {
        let mut quiet = 0;
        for _ in 0..60 {
            let (shapes, again) = self.frame();
            quiet = if again { 0 } else { quiet + 1 };
            if quiet == 3 {
                return shapes;
            }
        }
        panic!("the window keeps asking for frames");
    }

    fn at(&self, x: f64, y: f64) -> Pos2 {
        let (rect, t) = self.app.view.unwrap();
        let (sx, sy) = t.world_to_screen(x, y);
        Pos2::new(rect.min.x + sx as f32, rect.min.y + sy as f32)
    }

    /// The filled areas `shapes` paint over the world point.
    fn fills(&self, shapes: &[Shape], x: f64, y: f64) -> usize {
        fills(shapes, self.at(x, y))
    }
}

fn fills(shapes: &[Shape], p: Pos2) -> usize {
    let side = |a: Pos2, b: Pos2| (b - a).x * (p - a).y - (b - a).y * (p - a).x;
    shapes
        .iter()
        .filter(|shape| {
            let Shape::Mesh(mesh) = shape else {
                return false;
            };
            mesh.indices.chunks(3).any(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].pos);
                let sides = [side(a, b), side(b, c), side(c, a)];
                sides.iter().all(|s| *s > 0.0) || sides.iter().all(|s| *s < 0.0)
            })
        })
        .count()
}

fn scaled(xscale: f64, yscale: f64) -> Camera {
    Camera {
        xscale,
        yscale,
        ..Camera::STANDARD
    }
}

/// Nested half planes: the upper ones hold wherever the lower ones do.
fn nested(count: usize) -> Workbench {
    let lines: Vec<_> = (0..count)
        .map(|i| format!("r{i}(x, y) = y > x + sin(x) / 10 + {}", i as f64 / 10.0))
        .collect();
    Workbench::from_script(&lines.join("\n")).unwrap()
}

/// The inequalities of the reference, `saved-drawall-001`: each filled at
/// its own point and nowhere else.
#[test]
fn eight_inequalities_are_all_painted() {
    let mut w = Window::new(load(include_bytes!(
        "../../../../golden/ggb/saved/saved-drawall-001.xml"
    )));
    w.app.camera = Some(scaled(20.0, 20.0));
    let shapes = w.settled();
    for (name, x, y) in [
        ("corner", 8.0, 3.0),
        ("low", 8.0, -5.0),
        ("left", -4.0, -8.0),
        ("side", -8.0, 3.0),
        ("top", 0.0, 7.0),
        ("one", -2.03, 0.04),
        ("two", 0.03, 0.04),
        ("three", 2.03, 0.04),
    ] {
        assert_eq!(w.fills(&shapes, x, y), 1, "{name}");
    }
    assert_eq!(w.fills(&shapes, 0.0, 3.0), 0);
}

#[test]
fn a_moving_view_keeps_every_region_and_ends_with_the_exact_ones() {
    let mut w = Window::new(nested(12));
    let shapes = w.settled();
    assert_eq!(w.fills(&shapes, -2.0, 3.0), 12);
    for _ in 0..10 {
        w.app.camera.as_mut().unwrap().pan_pixels(7.0, 5.0);
        let (shapes, _) = w.frame();
        assert_eq!(w.fills(&shapes, -2.0, 3.0), 12);
    }
    assert!(w.settled() == w.afresh());
}

/// What the window keeps never shows: after each change it paints what a
/// window opened with the changed document paints.
#[test]
fn a_kept_region_follows_every_change() {
    let script = "a = 1\nf(x, y) = x - y\ng(x) = a x\nplane(x, y) = y > g(x)\n\
        both(x, y) = x^2 + y^2 < 4 && y > a\nother(x, y) = f(x, y) > 2 a\nband(x) = x > a + 2\nh(x) = x^2 - 3";
    let mut w = Window::new(Workbench::from_script(script).unwrap());
    let mut before = w.settled();
    let edit = |label: &'static str, field: Field, value: &'static str| {
        move |app: &mut App| {
            app.wb
                .edit_property(&[label.to_owned()], field, value, None)
                .unwrap_or_else(|e| panic!("{label} {field:?}: {e:?}"));
        }
    };
    let line = |text: &'static str| {
        move |app: &mut App| {
            app.wb.run_line(text).unwrap();
        }
    };
    type Change = Box<dyn Fn(&mut App)>;
    let changes: Vec<(&str, Change)> = vec![
        ("value", Box::new(line("a = 0.5"))),
        ("undo", Box::new(|app| assert!(app.undo()))),
        ("redo", Box::new(|app| assert!(app.redo()))),
        ("read function", Box::new(line("f(x, y) = x + y"))),
        ("curve", Box::new(line("h(x) = x^2 - 4"))),
        ("definition", Box::new(line("plane(x, y) = y < g(x)"))),
        ("colour", Box::new(edit("plane", Field::Color, "#ff0000"))),
        ("fill", Box::new(edit("both", Field::FillOpacity, "80"))),
        (
            "inverse",
            Box::new(edit("both", Field::FillInverse, "true")),
        ),
        ("axis", Box::new(edit("band", Field::ShowOnAxis, "true"))),
        ("hidden", Box::new(edit("other", Field::Visible, "false"))),
        ("shown", Box::new(edit("other", Field::Visible, "true"))),
        (
            "zoom",
            Box::new(|app| app.camera = Some(scaled(70.0, 70.0))),
        ),
        (
            "scales",
            Box::new(|app| app.camera = Some(scaled(70.0, 30.0))),
        ),
    ];
    for (name, change) in &changes {
        change(&mut w.app);
        let kept = w.settled();
        assert!(kept != before, "{name} changes the picture");
        assert!(kept == w.afresh(), "{name}");
        before = kept;
    }
}

#[test]
fn an_idle_frame_evaluates_no_region() {
    let mut w = Window::new(nested(8));
    w.settled();
    let before = geo_kernel::expr::work_done();
    w.frame();
    let idle = geo_kernel::expr::work_done() - before;
    let mut hidden = Window::new(Workbench::from_script("a = 1").unwrap());
    hidden.settled();
    let before = geo_kernel::expr::work_done();
    hidden.frame();
    assert_eq!(idle, geo_kernel::expr::work_done() - before);
}

/// A picture is painted once, so nothing of it may wait.
#[test]
fn a_picture_has_every_region() {
    let mut app = App::new(nested(40), None);
    app.camera = Some(Camera::STANDARD);
    let area = gif_export::area(&app, (600.0, 600.0));
    let mut renderer = ViewRenderer::scaled((600.0, 600.0), area, 1.0, (600, 600));
    let shapes = renderer.shapes(&mut app, |app, ui, rect| {
        crate::canvas::paint_picture(app, ui, rect, true);
    });
    let shapes: Vec<Shape> = shapes.into_iter().map(|shape| shape.shape).collect();
    let t = Camera::STANDARD.transform(600.0, 600.0);
    let (x, y) = t.world_to_screen(-4.0, 4.0);
    assert_eq!(fills(&shapes, Pos2::new(x as f32, y as f32)), 40);
}

/// The kernel draws new numbers without a new definition.
#[test]
fn a_region_with_random_numbers_follows_a_recomputation() {
    // Two fresh draws can land in the same raster cells. Seed before
    // building the expressions and sample each region between its two edges.
    for (script, sample_y) in [
        ("r(x, y) = y > sin(x) + 5 random()", Some(1.5)),
        ("f(x) = sin(x) + 5 random()\nr(x, y) = y > f(x)", Some(3.0)),
        (
            "p = RandomPolynomial(1, 1, 90)\nr(x, y) = y > sin(x) + p(1) / 90",
            Some(0.65),
        ),
        ("f(x) = x + 5 random()", None),
    ] {
        let mut wb = Workbench::default();
        wb.set_random_seed(1);
        for line in script.lines() {
            wb.run_line(line).unwrap();
        }
        let mut w = Window::new(wb);
        let before = w.settled();
        assert!(w.app.wb.recompute_construction());
        let kept = w.settled();
        if let Some(y) = sample_y {
            assert_ne!(
                w.fills(&before, 0.01, y),
                w.fills(&kept, 0.01, y),
                "{script}"
            );
        }
        assert!(kept == w.afresh(), "{script}");
        assert!(kept != before, "{script}: no new number");
    }
}

/// The value of the point is all that the region reads of the curve.
#[test]
fn a_region_that_reads_a_point_of_a_curve_is_kept() {
    let work = |script: &str| {
        let mut w = Window::new(Workbench::from_script(script).unwrap());
        w.settled();
        let before = geo_kernel::expr::work_done();
        w.frame();
        geo_kernel::expr::work_done() - before
    };
    let point = "i: x^3 + y^3 = 1\nP = Point(i)\n";
    let region = "r(x, y) = y > sin(x) + y(P) / 100 && y < cos(x) + 1";
    assert_eq!(work(&format!("{point}{region}")), work(point));
}

/// Regions that share the work of a frame take turns while a value they all
/// read changes in every frame.
#[test]
fn every_region_of_a_heavy_document_follows_a_moving_value() {
    let centre = |k: usize| (-7.5 + 3.75 * (k % 5) as f64, -7.0 + 3.8 * (k / 5) as f64);
    let mut lines = vec!["a = 0".to_owned()];
    for k in 0..20 {
        let (x, y) = centre(k);
        lines.push(format!(
            "s{k}(x, y) = (x - ({x}))^2 + (y - ({y}) - a)^2 < 0.64 && y > x^2 / 100 - 20 \
             && y < 20 - x^2 / 100 && x < 20 + y^2 / 50"
        ));
    }
    let mut w = Window::new(Workbench::from_script(&lines.join("\n")).unwrap());
    w.app.camera = Some(Camera {
        cx: 0.0,
        cy: 0.0,
        ..scaled(30.0, 30.0)
    });
    let shapes = w.settled();
    let filled = |k: &usize| {
        let (x, y) = centre(*k);
        w.fills(&shapes, x + 0.1, y + 0.2) == 1
    };
    let start: Vec<_> = (0..20).filter(filled).collect();
    assert_eq!(start.len(), 20, "{start:?} {:?}", w.app.view);
    let a = w.app.wb.construction().id("a").unwrap();
    let mut shapes = Vec::new();
    for frame in 1..=120 {
        w.app.wb.set_export_frame(a, 1.9 * f64::from(frame) / 120.0);
        shapes = w.frame().0;
    }
    let late: Vec<_> = (0..20)
        .filter(|&k| {
            let (x, y) = centre(k);
            // six frames move a disc by 0.1
            w.fills(&shapes, x + 0.1, y + 1.9 + 0.65) == 0
        })
        .collect();
    assert!(late.is_empty(), "{late:?}");
}
