//! The order of two tangents after the journal is replayed and after the
//! document is saved and read again.

use super::*;

/// A document opened with `P` in the circle, where it has no tangents.
fn opened(circle: &str) -> Workbench {
    let mut w = Workbench::from_script(&format!(
        "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nc = {circle}\nP = (a + 2, 0.5)\n\
         g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n"
    ))
    .unwrap();
    set(&mut w, -2.0);
    reopened(&w)
}

fn reopened(w: &Workbench) -> Workbench {
    let bytes = w.export_ggb(None).unwrap();
    let mut w = Workbench::default();
    w.load_bytes(&bytes, "tangents.ggb").unwrap();
    w
}

fn set(w: &mut Workbench, a: f64) {
    assert!(w.set_number(w.construction().id("a").unwrap(), a));
}

/// The pointer takes the point `label` to `to` in `steps` steps.
fn drag(w: &mut Workbench, label: &str, to: (f64, f64), steps: u32) {
    let id = w.construction().id(label).unwrap();
    let (x, y) = w.construction().point(id).unwrap();
    w.begin_gesture();
    for step in 1..=steps {
        let t = f64::from(step) / f64::from(steps);
        assert!(w.move_point(id, x + t * (to.0 - x), y + t * (to.1 - y)));
    }
    w.end_gesture();
}

/// `label` is animated for `frames` frames.
fn play(w: &mut Workbench, label: &str, frames: u32) {
    let id = w.construction().id(label).unwrap();
    assert!(w.toggle_animation(id).unwrap());
    for _ in 0..frames {
        w.animate(10.0);
    }
    w.set_animation_running(false);
}

fn images(w: &Workbench) -> [Option<(f64, f64)>; 2] {
    points(w, ["R", "S"])
}

fn points(w: &Workbench, labels: [&str; 2]) -> [Option<(f64, f64)>; 2] {
    let c = w.construction();
    labels.map(|label| c.point(c.id(label).unwrap()))
}

fn assert_near(actual: [Option<(f64, f64)>; 2], expected: [(f64, f64); 2], what: &str) {
    for (p, (x, y)) in actual.into_iter().zip(expected) {
        let (u, v) = p.unwrap();
        assert!((u - x).hypot(v - y) < 1e-3, "{what}: {actual:?}");
    }
}

/// Every way to build the document again gives the images `expected`.
fn assert_kept(w: &mut Workbench, expected: [(f64, f64); 2], what: &str) {
    assert_near(images(w), expected, what);
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_near(
        images(w),
        expected,
        &format!("{what}, an unrelated deletion"),
    );
    assert!(w.undo());
    assert_near(images(w), expected, &format!("{what}, undo"));
    assert!(w.undo());
    assert!(w.redo());
    assert_near(images(w), expected, &format!("{what}, redo"));
    let text = w.snapshot_text();
    let mut stored = Workbench::default();
    assert!(stored.restore_text(&text).unwrap().is_empty());
    assert_near(images(&stored), expected, &format!("{what}, stored"));
    assert_eq!(stored.snapshot_text(), text, "{what}");
    assert_near(images(&reopened(w)), expected, &format!("{what}, reopened"));
}

fn move_point(w: &mut Workbench, label: &str, x: f64, y: f64) {
    assert!(w.move_point(w.construction().id(label).unwrap(), x, y));
}

/// The images of `Q` in the first and in the second tangent, which GeoGebra
/// has at the end of `tangentpair-point-002`.
fn assert_images(w: &Workbench, what: &str) {
    let c = w.construction();
    for (label, (x, y)) in [("R", (-0.140, 2.557)), ("S", (-1.092, -1.249))] {
        let (u, v) = c.point(c.id(label).unwrap()).unwrap();
        assert!((u - x).hypot(v - y) < 1e-3, "{what}: {label} = ({u}, {v})");
    }
}

/// A document opened with `P` in the circle, where it has no tangents. The
/// circle leaves `P` in small steps. The journal keeps the step that defines
/// the pair and the next one, which fixes its order, and merges all others.
/// Every way to build the document again keeps the first tangent.
#[test]
fn a_dragged_centre_keeps_the_order_of_the_tangents() {
    let mut w = Workbench::from_script(
        "O = (0, 0)\nc = Circle(O, 1)\nP = (2, 0.5)\ng = Tangent(P, c)\nQ = (2, 1)\n\
         R = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n",
    )
    .unwrap();
    move_point(&mut w, "P", 0.0, 0.5);
    w = reopened(&w);
    let entries = w.log.len();
    w.begin_gesture();
    for step in 1..=11 {
        move_point(&mut w, "O", 0.0, f64::from(step) / 5.0);
    }
    w.end_gesture();
    assert_eq!(w.log.len(), entries + 4, "the drag is four entries");
    assert_images(&w, "drag");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_images(&w, "an unrelated deletion");
    assert!(w.undo());
    assert_images(&w, "undo of the deletion");
    assert!(w.undo());
    assert!(w.redo());
    assert_images(&w, "redo of the drag");
    let mut copy = Workbench::default();
    copy.restore_text(&w.snapshot_text()).unwrap();
    assert_images(&copy, "snapshot");
    assert_images(&reopened(&w), "reopened");
}

/// Moves `P` through `spots` in one gesture. The slope `q` of the first
/// tangent stays the same when the document is built again.
fn assert_slope_stays(w: &mut Workbench, spots: &[(f64, f64)], what: &str) {
    let slope = |w: &Workbench| {
        let c = w.construction();
        c.numeric_value(c.label(c.id("q").unwrap())).unwrap()
    };
    w.begin_gesture();
    for &(x, y) in spots {
        move_point(w, "P", x, y);
    }
    w.end_gesture();
    let before = slope(w);
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert!((slope(w) - before).abs() < 1e-9, "{what}: {before}");
}

/// The step onto the circle, where the two tangents are one line, decides no
/// order. It does not take the place of the step that defined the pair.
#[test]
fn a_step_onto_the_circle_keeps_the_step_that_defined_the_pair() {
    let mut w = Workbench::from_script(
        "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n{g, h} = Tangent(P, c)\nq = Slope(g)\n\
         Z = (5, 5)\n",
    )
    .unwrap();
    let spots = [(0.0, 2.0), (1.0, 0.0), (0.0, -2.0)];
    assert_slope_stays(&mut w, &spots, "over the circle");
}

/// A tool has a pair of its own, and the order of this pair stays too.
#[test]
fn a_tool_keeps_the_order_of_its_tangents() {
    let source = Workbench::from_script(
        "A = (0, 0)\nP = (2, 0.5)\n{g, h} = Tangent(P, Circle(A, 1))\nq = Slope(g)\n",
    )
    .unwrap();
    let texts = geo_import::tools::draft::Texts {
        command: "FirstSlope".into(),
        name: "FirstSlope".into(),
        ..Default::default()
    };
    let mut w = Workbench::from_script("A = (0, 0)\nP = (0.5, 0)\nZ = (5, 5)\n").unwrap();
    let inputs = ["A", "P"].map(str::to_owned);
    let draft = source.tool_draft().unwrap();
    let tool = draft
        .create(&inputs, &["q".to_owned()], &texts, w.custom_tools())
        .unwrap();
    w.add_custom_tool(tool).unwrap();
    w.run_line("q = FirstSlope(A, P)").unwrap();
    assert_slope_stays(&mut w, &[(0.0, 2.0), (0.0, -2.0)], "in a tool");
}

/// `tangentpair-point-001`. Both jumps stay in the journal, since the second
/// one decides the order.
#[test]
fn a_slider_that_moves_the_circle_and_the_point_keeps_the_order_of_the_tangents() {
    let mut w = opened("Circle(O, sqrt(2 - a) / 2)");
    set(&mut w, 1.0);
    set(&mut w, -5.0);
    assert_kept(&mut w, [(-1.801, -4.380), (1.480, 2.776)], "slider");
}

/// `P` is dragged out of the circle, and then the circle moves alone.
#[test]
fn undoing_a_new_point_keeps_the_order_of_dragged_tangents() {
    for (point, centre, expected) in [
        ((2.0, 0.0), (0.0, 1.0), [(1.040, 0.280), (2.000, -1.000)]),
        ((2.1, -0.3), (0.1, 1.0), [(0.971, 0.352), (1.635, -1.518)]),
        ((0.9, 0.5), (-0.1, 1.5), [(-0.200, 1.000), (2.000, 0.000)]),
    ] {
        let mut w = Workbench::from_script(
            "O = (0, 0)\nc = Circle(O, 1)\nP = (0, 0.5)\n{g_1, g_2} = Tangent(P, c)\n\
             Q = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n",
        )
        .unwrap();
        drag(&mut w, "P", point, 20);
        drag(&mut w, "O", centre, 20);
        assert_near(images(&w), expected, "live");
        w.run_line("A = (6, 5)").unwrap();
        assert!(w.undo());
        assert_near(images(&w), expected, "a new point undone");
        assert_kept(&mut w, expected, "drags");
        w.run_line("c = Circle(O, 1 + 0)").unwrap();
        assert_near(images(&w), expected, "the circle redefined");
    }
}

/// The file has `P` on the circle. Its second tangent is hidden until `P`
/// leaves the circle, and stays when `P` comes back. An undo step is a file
/// again, a deletion is none.
#[test]
fn a_point_that_came_back_to_the_circle_keeps_both_tangents_until_an_undo() {
    let w = Workbench::from_script(
        "O = (0, 0)\nc = Circle(O, 1)\nP = (1, 0)\n{g_1, g_2} = Tangent(P, c)\n\
         Q = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n",
    )
    .unwrap();
    let mut w = reopened(&w);
    assert_eq!(images(&w)[1], None);
    drag(&mut w, "P", (2.0, 0.5), 10);
    drag(&mut w, "P", (1.0, 0.0), 10);
    assert_near(images(&w), [(0.0, 1.0); 2], "live");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_near(images(&w), [(0.0, 1.0); 2], "an unrelated deletion");
    assert!(w.undo());
    assert!(images(&w)[0].is_some() && images(&w)[1].is_none(), "undo");
    assert!(w.redo());
    assert!(images(&w)[0].is_some() && images(&w)[1].is_none(), "redo");
}

/// The undo and the redo of a drag move the point and read no file: a point
/// that comes back to the circle has two tangents. The saved file has both,
/// and opening it makes one.
#[test]
fn the_undo_of_a_drag_keeps_the_second_tangent() {
    let mut w = Workbench::from_script(
        "O = (0, 0)\nc = Circle(O, 1)\nP = (2, 0.5)\ng = Tangent(P, c)\nQ = (2, 1)\n\
         R = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\n",
    )
    .unwrap();
    let both = [(0.0, 1.0); 2];
    let point = w.construction().id("P");
    for x in [1.0, 2.0] {
        w.begin_drag(point);
        move_point(&mut w, "P", x, 0.0);
        w.end_gesture();
    }
    assert!(w.undo());
    assert_near(images(&w), both, "undo");
    assert!(w.undo());
    assert!(w.redo());
    assert_near(images(&w), both, "redo");
    let bytes = w.export_ggb(None).unwrap();
    let mut file = Workbench::default();
    file.load_for_export(&bytes, "tangents.ggb").unwrap();
    assert!(images(&file)[0].is_some() && images(&file)[1].is_none());
}

/// Only the point of the second tangent is on the arc. A file gives it to the
/// first one (`tangentpair-lone-001`), a deletion does not.
#[test]
fn a_file_gives_the_only_tangent_of_an_arc_to_the_first() {
    let mut w = Workbench::from_script(
        "O = (0, 0)\nc = CircularArc(O, (-0.342, -0.94), (-0.94, -0.342))\nP = (2, 0.5)\n\
         g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n",
    )
    .unwrap();
    move_point(&mut w, "P", -2.0, 0.5);
    let lone = |w: &Workbench| images(w).map(|p| p.is_some());
    assert_eq!(lone(&w), [false, true]);
    assert_eq!(lone(&reopened(&w)), [true, false], "reopened");
    let mut stored = Workbench::default();
    stored.restore_text(&w.snapshot_text()).unwrap();
    assert_eq!(lone(&stored), [true, false], "stored");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_eq!(lone(&w), [false, true], "an unrelated deletion");
}

/// The frames are not in the journal, and one of them decides the order.
#[test]
fn an_animation_keeps_the_order_of_the_tangents() {
    let mut w = opened("Circle((0, (a + 2) / 2), 1)");
    set(&mut w, -4.0);
    play(&mut w, "a", 33);
    let expected = [(0.568, 0.049), (1.842, 1.168)];
    assert_near(images(&w), expected, "frames");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_near(images(&w), expected, "an unrelated deletion");
    // Desktop 112919f. Pausing the timer records no undo step.
    // Undoing deleteSelectedObjects reads the file at the start of
    // the run (a=-4), while redo reads the last frame (a=-0.7).
    let start = [(-4.483, -2.676), (1.353, -1.737)];
    let value = |w: &Workbench| w.construction().numeric_value("a").unwrap();
    assert!(w.undo());
    assert_eq!(value(&w), -4.0);
    assert_near(images(&w), start, "undo");
    assert!(w.redo());
    assert_eq!(value(&w), -0.7);
    assert_near(images(&w), expected, "redo");
    assert!(w.undo());
    w.run_line("c = Circle((0, (a + 2) / 2), 1 + 0)").unwrap();
    assert_near(images(&w), start, "the circle redefined");
}

/// The second jump exchanges the tangents, after another slider has played.
#[test]
fn undo_after_an_animation_gives_each_step_its_own_order() {
    let mut w = opened("Circle(O, 1)");
    w.run_line("b = Slider(0, 10, 0.1)").unwrap();
    set(&mut w, 0.0);
    play(&mut w, "b", 3);
    set(&mut w, -4.0);
    let exchanged = [(1.715, 2.065), (-2.227, -3.525)];
    assert_near(images(&w), exchanged, "live");
    assert!(w.undo());
    assert_near(images(&w), [(1.750, 0.067), (2.499, 0.466)], "undo");
    assert!(w.redo());
    assert_near(images(&w), exchanged, "redo");
}

/// With continuity on every move takes the nearest points, while the journal
/// is replayed without it.
#[test]
fn a_session_with_continuity_keeps_the_order_of_the_tangents() {
    let mut w = opened("Circle((0, (a + 2) / 2), 1)");
    w.set_option(crate::options::Opt::Continuity, "true")
        .unwrap();
    set(&mut w, 0.0);
    set(&mut w, -4.0);
    let expected = [(-4.483, -2.676), (1.353, -1.737)];
    assert_near(images(&w), expected, "live");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_near(images(&w), expected, "an unrelated deletion");
    assert!(w.undo());
    assert_near(images(&w), expected, "undo");
}

/// The replay exchanges the tangents, and they are given back afterwards. The
/// points of two circles that depend on one of them do not take the points
/// nearest to those of the replay.
#[test]
fn points_that_depend_on_a_tangent_given_back_keep_their_order() {
    let mut w = Workbench::from_script(
        "a = Slider(-5, 5, 0.1)\nc = Circle((0, (a + 2) / 2), 1)\nP = (a + 2, 0.5)\n\
         g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nd = Circle(R, 2)\n\
         e = Circle((1, 0.5), 2)\nU = Intersect(d, e, 1)\nV = Intersect(d, e, 2)\n",
    )
    .unwrap();
    set(&mut w, -2.0);
    let mut w = reopened(&w);
    w.set_option(crate::options::Opt::Continuity, "true")
        .unwrap();
    set(&mut w, -4.0);
    set(&mut w, -0.5);
    let expected = [(-0.986, 0.734), (2.899, -0.128)];
    assert_near(points(&w, ["U", "V"]), expected, "live");
    w.begin_gesture();
    set(&mut w, 4.7);
    w.cancel_gesture();
    assert_near(points(&w, ["U", "V"]), expected, "a cancelled slide");
    assert!(w.undo());
    assert!(w.redo());
    assert_near(points(&w, ["U", "V"]), expected, "undo and redo");
}

/// `inserted` with the images of `Q` in its lines `g` and `h`.
fn with_images(inserted: &str) -> Workbench {
    let images = "Q = (2, 1)\nR = Reflect(Q, g)\nS = Reflect(Q, h)\n";
    Workbench::from_script(&format!("{inserted}{images}")).unwrap()
}

/// An inserted pair takes one name of another. It is that of its file, however
/// like the other one it is. The images are those of GeoGebra.
#[test]
fn a_pair_inserted_over_another_has_nothing_of_it() {
    for (point, jumps, pair, expected) in [
        (
            "(1, 0)",
            &[][..],
            "l: x = -1\n{g, h} = Tangent(l, k)",
            [(0.0, 1.0), (-4.0, 1.0)],
        ),
        (
            "(0, 0.5)",
            &[2.0, -2.0],
            "N = (-2, 0.5)\n{g, h} = Tangent(N, k)",
            [(-2.227, -3.525), (1.715, 2.065)],
        ),
    ] {
        let source = with_images(&format!("M = (0, 0)\nk = Circle(M, 1)\n{pair}\n"));
        assert_near(images(&source), expected, "source");
        let mut w = Workbench::from_script(&format!(
            "O = (0, 0)\nc = Circle(O, 1)\nP = {point}\n{{a, g}} = Tangent(P, c)\n"
        ))
        .unwrap();
        for &x in jumps {
            move_point(&mut w, "P", x, 0.5);
        }
        let mut file = source.copy_for_insert().unwrap().unwrap();
        w.insert_objects(&mut file, true).unwrap();
        assert_near(images(&w), expected, pair);
    }
}

/// With continuity on the tangents have an order that the journal does not
/// give. An inserted and a duplicated pair have it too, and a new name keeps it.
#[test]
fn copies_and_new_names_keep_the_order_of_the_tangents() {
    let mut w = opened("Circle((0, (a + 2) / 2), 1)");
    w.set_option(crate::options::Opt::Continuity, "true")
        .unwrap();
    set(&mut w, 0.0);
    set(&mut w, -4.0);
    let expected = [(-4.483, -2.676), (1.353, -1.737)];
    assert_near(images(&w), expected, "live");
    let mut file = w.copy_for_insert().unwrap().unwrap();
    let mut other = Workbench::default();
    other.insert_objects(&mut file, false).unwrap();
    assert_near(images(&other), expected, "inserted");
    w.insert_objects(&mut file, false).unwrap();
    assert_near(images(&w), expected, "the original");
    assert_near(points(&w, ["R_{1}", "S_{1}"]), expected, "duplicated");
    w.rename("g_{1}", "first").unwrap();
    assert_near(images(&w), expected, "renamed");
    assert!(w.undo());
    assert_near(images(&w), expected, "undo of the new name");
}

/// The first jump leaves the order open. A refused step does not settle it.
#[test]
fn a_refused_batch_leaves_the_order_open() {
    let mut w = with_images("O = (0, 0)\nc = Circle(O, 1)\nP = (0, 0.5)\n{g, h} = Tangent(P, c)\n");
    move_point(&mut w, "P", 2.0, 0.5);
    let lines = ["Z = (5, 5)", "Nonsense(Z)"].map(str::to_owned);
    assert!(w.run_lines(&lines).is_err());
    w.begin_gesture();
    move_point(&mut w, "O", 0.0, 0.1);
    w.cancel_gesture();
    move_point(&mut w, "P", -2.0, 0.5);
    assert_near(
        images(&w),
        [(1.715, 2.065), (-2.227, -3.525)],
        "the second jump",
    );
}

/// More pairs than the undo step keeps orders of conics.
#[test]
fn an_undo_hides_the_second_tangent_of_every_pair() {
    let mut script = "O = (0, 0)\nc = Circle(O, 1)\nP = (1, 0)\n".to_owned();
    for i in 1..=1025 {
        script += &format!("{{g_{{{i}}}, h_{{{i}}}}} = Tangent(P, c)\n");
    }
    let shown = |w: &Workbench| {
        let c = w.construction();
        let second = |i: &usize| c.value(c.id(&format!("h_{{{i}}}")).unwrap()).is_defined();
        (1..=1025).filter(second).count()
    };
    let mut w = Workbench::from_script(&script).unwrap();
    w.run_line("Z = (5, 5)").unwrap();
    drag(&mut w, "P", (2.0, 0.0), 1);
    drag(&mut w, "P", (1.0, 0.0), 1);
    assert_eq!(shown(&w), 1025);
    w.run_line("Y = (6, 5)").unwrap();
    assert!(w.undo());
    assert_eq!(shown(&w), 0);
}

/// Two jumps exchange the tangents. By its source the reference builds the
/// document again for a merged point (`Construction.replace`), which keeps
/// the order of two tangents that stay where they are.
#[test]
fn a_merged_point_keeps_exchanged_tangents_only_where_they_are() {
    for (x, expected) in [
        (-2.0, [(1.715, 2.065), (-2.227, -3.525)]),
        (-2.1, [(-2.023, -3.630), (1.744, 2.011)]),
    ] {
        let mut w = Workbench::from_script(&format!(
            "I = ({x}, 0.5)\nO = (0, 0)\nc = Circle(O, 1)\nP = (0, 0.5)\n\
             {{g_1, g_2}} = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\n"
        ))
        .unwrap();
        drag(&mut w, "P", (2.0, 0.5), 1);
        drag(&mut w, "P", (-2.0, 0.5), 1);
        assert_near(images(&w), [(1.715, 2.065), (-2.227, -3.525)], "live");
        let c = w.construction();
        assert!(w.merge_point(c.id("P").unwrap(), c.id("I").unwrap()));
        assert_near(images(&w), expected, &format!("merged at {x}"));
    }
}

/// `tangentpair-read-004`: with its new definition the circle is read from a
/// file, and the tangents get another order than from the moves in the journal.
#[test]
fn a_cancelled_or_failed_change_keeps_the_order_of_the_tangents() {
    let mut w = opened("Circle(O, 1 + 0 a)");
    set(&mut w, 0.0);
    set(&mut w, -4.0);
    w.run_line("c = Circle(O, 1.1 + 0 a)").unwrap();
    let expected = [(-2.679, -3.474), (1.516, 2.473)];
    assert_near(images(&w), expected, "the circle redefined");
    w.begin_gesture();
    assert!(w.move_point(w.construction().id("O").unwrap(), 3.0, 4.0));
    w.cancel_gesture();
    assert_near(images(&w), expected, "a cancelled drag");
    let lines = ["O = (3, 4)".to_owned(), "A = Foo(".to_owned()];
    assert!(w.exec_lines(&lines, false).is_err());
    assert_near(images(&w), expected, "a line that failed");
}

/// GeoGebra reads the document from a file for the new definition of the
/// circle and of a point, and puts another constant into the command it has.
#[test]
fn a_new_definition_before_a_pair_gives_the_tangents_the_names_of_the_reference() {
    let chain = "i = Circle((0, -3), n)\nP = (a + 2, -2.5)\nh = Tangent(P, i)\n";
    let crossing = "k = Line((0, 2.5), (1, 2.5))\nv = Circle((a, 2.5), 3)\nT = (a - 3.3, 2.4)\n";
    let own = "c = Circle((0, 0), 1)\n";
    for (before, circle, places, line, expected) in [
        (
            format!("{chain}T = Reflect((3, 0), h_1)\n"),
            own,
            &[-2.0, 0.0, -4.0][..],
            "i = Circle((0, -3), 1.1 n)",
            [(2.125, 0.898), (-2.237, 3.071)],
        ),
        (
            format!("{chain}T = Reflect((0, -6), h_1)\n"),
            own,
            &[-2.0, 0.0, -4.0],
            "T = Reflect((0, -5.9), h_1)",
            [(1.833, 0.223), (-3.629, -2.182)],
        ),
        (
            crossing.to_owned(),
            "c = Circle(T + (0.5, -2.5), 1)\n",
            &[-1.0],
            "T = Intersect(k, v, 1)",
            [(-4.771, -3.636), (-10.099, 3.524)],
        ),
    ] {
        let mut w = Workbench::from_script(&format!(
            "a = Slider(-5, 5, 0.1)\nn = 1\n{before}{circle}g = Tangent(T, c)\n\
             Q = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\n"
        ))
        .unwrap();
        for (i, a) in places.iter().enumerate() {
            set(&mut w, *a);
            if i == 0 {
                w = reopened(&w);
            }
        }
        w.run_line(line).unwrap();
        assert_near(images(&w), expected, line);
    }
}

/// The kernel replaces some objects in place; the pair is read all the same,
/// from the input bar and from a script.
#[test]
fn an_object_replaced_in_place_gives_the_tangents_the_names_of_the_reference() {
    for scripted in [false, true] {
        let mut w = Workbench::from_script(
            "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nc = Circle(O, 1)\nP = (a + 2, 0.5)\n\
             g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n",
        )
        .unwrap();
        set(&mut w, -2.0);
        let mut w = reopened(&w);
        set(&mut w, 0.0);
        let before = images(&w).map(Option::unwrap);
        if scripted {
            w.define("P = (-2, 0.5)").unwrap();
        } else {
            w.run_line("P = (-2, 0.5)").unwrap();
        }
        let expected = [(-2.227, -3.525), (1.715, 2.065)];
        assert_near(images(&w), expected, "replaced");
        assert!(w.undo());
        assert_near(images(&w), before, "undo");
        assert!(w.redo());
        assert_kept(&mut w, expected, "redo");
    }
}

/// The new value of a slider with a script is recorded before the tangents
/// move, and the next one replaces it, though both decide the order. The pair
/// keeps it without an entry of its own in the journal.
#[test]
fn a_slider_with_a_script_keeps_the_order_and_a_short_journal() {
    let mut w = opened("Circle(O, 1)");
    w.run_line("n = 1").unwrap();
    // The script then records nothing.
    w.set_number(w.construction().id("n").unwrap(), 1.0);
    w.attach_script("a", "update", "SetValue(n, 1)").unwrap();
    w.set_scripts_allowed(true);
    let entries = w.log.len();
    w.begin_gesture();
    for step in 0..400 {
        set(&mut w, [0.0, -4.0][step % 2]);
    }
    w.end_gesture();
    assert_eq!(w.log.len(), entries + 1);
    let expected = [(1.715, 2.065), (-2.227, -3.525)];
    assert_kept(&mut w, expected, "script");
    set(&mut w, 0.0);
    assert!(w.undo());
    assert_near(images(&w), expected, "the next step undone");
}

/// The definitions of a script cost what they compute.
#[test]
fn definitions_before_a_pair_leave_the_budget_of_a_script() {
    let mut script =
        "a = 1\nO = (0, 0)\nc = Circle(O, 1)\nP = (3, 2)\ng = Tangent(P, c)\n".to_owned();
    for i in 0..3000 {
        script += &format!("p{i} = ({i}, 7)\n");
    }
    let mut w = Workbench::from_script(&script).unwrap();
    let lines: Vec<_> = (100..200).map(|i| format!("O = (0, a / {i})")).collect();
    w.attach_script("a", "update", &lines.join("\n")).unwrap();
    w.set_scripts_allowed(true);
    set(&mut w, 2.0);
    assert_near(
        points(&w, ["O", "O"]),
        [(0.0, 2.0 / 199.0); 2],
        "the last line",
    );
}

/// The script reads the tangents that the new definition gives.
#[test]
fn an_update_script_reads_the_tangents_after_the_new_definition() {
    let mut w = opened("Circle(O, 1)");
    w.run_line("s = 0").unwrap();
    set(&mut w, 0.0);
    w.attach_script("P", "update", "SetValue(s, x(R))").unwrap();
    w.set_scripts_allowed(true);
    w.run_line("P = (-2, 0.5)").unwrap();
    assert_near(images(&w), [(-2.227, -3.525), (1.715, 2.065)], "replaced");
    let seen = w.construction().numeric_value("s").unwrap();
    assert!((seen + 2.227).abs() < 1e-3, "{seen}");
}
