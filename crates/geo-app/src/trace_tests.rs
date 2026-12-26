//! Traces in the window and in the pictures.

use crate::geom::ToEgui;
use crate::headless::{press, Headless, Profile};
use crate::trace::kept;
use crate::workbench::Workbench;
use eframe::egui::{vec2, Event, PointerButton};

const DT: f64 = 1.0 / 30.0;

fn window(script: &str, traced: &[&str]) -> Headless {
    let mut wb = Workbench::from_script(script).unwrap();
    wb.set_scripts_allowed(true);
    for label in traced {
        wb.run_command(&format!("SetTrace({label}, true)")).unwrap();
    }
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 600.0), 1.0);
    h.frame(DT, vec![]);
    h
}

fn set(h: &mut Headless, label: &str, value: f64) {
    let id = h.app.wb.construction().id(label).unwrap();
    h.app.wb.set_export_frame(id, value);
    h.frame(DT, vec![]);
}

fn drawings(h: &Headless) -> usize {
    kept(h.ctx()).0
}

#[test]
fn each_drawing_of_a_traced_object_stays() {
    let mut h = window("a = Slider(0, 9)\nA = (a / 3, 1)\nB = (a / 3, 2)", &["A"]);
    assert_eq!(drawings(&h), 1);
    let one = kept(h.ctx()).1;
    for k in 1..=5 {
        set(&mut h, "a", f64::from(k));
    }
    assert_eq!(drawings(&h), 6);
    assert_eq!(kept(h.ctx()).1, 6 * one);
    // a frame without a change adds none
    for _ in 0..5 {
        h.frame(DT, vec![]);
    }
    assert_eq!(drawings(&h), 6);
    // a trace is neither an undo step nor part of the file
    assert!(!h.app.wb.snapshot_text().contains("trace ="));
    // the trace that is there stays when the flag goes
    h.app.wb.run_command("SetTrace(A, false)").unwrap();
    set(&mut h, "a", 8.0);
    assert_eq!(drawings(&h), 6);
}

#[test]
fn a_new_view_starts_the_traces_again() {
    let mut h = window("a = Slider(0, 9)\nA = (a / 3, 1)", &["A"]);
    set(&mut h, "a", 1.0);
    set(&mut h, "a", 2.0);
    assert_eq!(drawings(&h), 3);
    let mut camera = h.app.camera.unwrap();
    camera.cx += 0.5;
    h.app.camera = Some(camera);
    h.frame(DT, vec![]);
    assert_eq!(drawings(&h), 0);
    h.frame(DT, vec![]);
    assert_eq!(drawings(&h), 1);
    set(&mut h, "a", 1.0);
    assert_eq!(drawings(&h), 2);
    h.app.decor.grid = !h.app.decor.grid;
    h.frame(DT, vec![]);
    h.frame(DT, vec![]);
    assert_eq!(drawings(&h), 1);
}

#[test]
fn a_dragged_point_leaves_each_place_and_a_hidden_one_none() {
    let mut h = window("A = (1, 1)\nB = (2, 2)", &["A", "B"]);
    let (_, both) = kept(h.ctx());
    let b = h.app.wb.construction().id("B").unwrap();
    h.app.wb.toggle_visible(b);
    h.frame(DT, vec![]);
    // A did not move and B is gone
    assert_eq!(kept(h.ctx()), (1, both));
    let (rect, t) = h.app.view.unwrap();
    let (x, y) = t.world_to_screen(1.0, 1.0);
    let at = rect.egui().min + vec2(x as f32, y as f32);
    let button = PointerButton::Primary;
    let place = |h: &Headless| {
        let c = h.app.wb.construction();
        format!("{:?}", c.value(c.id("A").unwrap()))
    };
    let mut last = place(&h);
    let mut moves = 0;
    h.frame(DT, vec![Event::PointerMoved(at), press(at, button, true)]);
    for k in 1..=6 {
        let to = at + vec2(37.0 * k as f32, 11.0);
        h.frame(DT, vec![Event::PointerMoved(to)]);
        let now = place(&h);
        moves += usize::from(now != last);
        last = now;
    }
    assert!(moves >= 3, "{moves}");
    assert_eq!(kept(h.ctx()), (1 + moves, both + moves * both / 2));
    h.frame(DT, vec![press(at, button, false)]);
}

/// The undo of a drag loads no document; that of another step does.
#[test]
fn the_undo_of_a_drag_leaves_the_trace() {
    let mut h = window("A = (1, 1)", &["A"]);
    let (rect, t) = h.app.view.unwrap();
    let (x, y) = t.world_to_screen(1.0, 1.0);
    let at = rect.egui().min + vec2(x as f32, y as f32);
    let button = PointerButton::Primary;
    h.frame(DT, vec![Event::PointerMoved(at), press(at, button, true)]);
    for k in 1..=4 {
        let to = at + vec2(37.0 * k as f32, 0.0);
        h.frame(DT, vec![Event::PointerMoved(to)]);
    }
    h.frame(DT, vec![press(at + vec2(148.0, 0.0), button, false)]);
    let dragged = drawings(&h);
    assert!(dragged >= 2, "{dragged}");
    assert!(h.app.wb.undo());
    h.frame(DT, vec![]);
    assert_eq!(drawings(&h), dragged + 1);
    assert!(h.app.wb.redo());
    h.frame(DT, vec![]);
    assert_eq!(drawings(&h), dragged + 2);
    // the second one undoes SetTrace
    for _ in 0..2 {
        assert!(h.app.wb.undo());
        h.frame(DT, vec![]);
    }
    assert_eq!(drawings(&h), 0);
}

#[test]
fn an_object_at_rest_is_not_drawn_again() {
    let mut h = window(
        "a = Slider(0, 9)\nA = (1, 1)\nB = (a / 3, 2)\nC = (3, 3)",
        &["A", "B", "C"],
    );
    let (_, three) = kept(h.ctx());
    for k in 1..=4 {
        set(&mut h, "a", f64::from(k));
    }
    assert_eq!(kept(h.ctx()), (5, three + 4 * three / 3));
}

#[test]
fn a_traced_object_leaves_the_curves_of_a_pan_alone() {
    let script: String = (0..12)
        .map(|k| format!("g_{{{k}}}(x) = cos({k} x) + 2\n"))
        .chain(["f(x) = sin(x)".to_owned()])
        .collect();
    let pan = |traced: &[&str]| {
        let mut h = window(&script, traced);
        for _ in 0..5 {
            h.frame(DT, vec![]);
        }
        let before = crate::curves::curves_tessellated();
        for _ in 0..10 {
            let mut camera = h.app.camera.unwrap();
            camera.cx += 0.01;
            h.app.camera = Some(camera);
            h.frame(DT, vec![]);
        }
        crate::curves::curves_tessellated() - before
    };
    assert_eq!(pan(&["f"]), pan(&[]));
}

#[test]
fn the_trace_of_many_frames_is_bounded() {
    let mut h = window(
        "a = Slider(0, 1000000, 1)\nf(x) = sin(a + 40 x)\nL = Sequence((k / 100, sin(a + k)), k, 1, 300)",
        &["f", "L"],
    );
    for k in 1..=400 {
        set(&mut h, "a", f64::from(k));
    }
    let (count, vertices) = kept(h.ctx());
    assert!(count < 400 && vertices <= 400_000, "{count} {vertices}");
    assert!(count > 1);
}

/// Samples closer than half a pixel cost the trace of a locus nothing.
#[test]
fn a_long_locus_leaves_a_trace() {
    let mut h = window(
        "a = Slider(0, 9)\nl = SolveODE(x, -y, 3, a, 100, 0.001)",
        &["l"],
    );
    for k in 1..=8 {
        set(&mut h, "a", f64::from(k) / 4.0);
    }
    let (drawings, vertices) = kept(h.ctx());
    assert!(drawings >= 3, "{drawings} {vertices}");
}
