//! The written files are read back and compared with the rendered frames.

use super::*;
use crate::gif::tests::decode;
use crate::headless::{Headless, Profile};
use geo_kernel::Id;
use std::collections::HashSet;

const DT: f64 = 1.0 / 30.0;
const SCRIPT: &str = "a = Slider(0, 2, 0.5)\nA = (a, 1)\nB = (-2, -1)\ns = Segment(A, B)\n\
    c = Circle(B, 1)\nt = Polygon((0, 0), (1, 0), A)";

/// A directory of one test, removed with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path =
            std::env::temp_dir().join(format!("geokernel-gif-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(script: &str) -> App {
    let mut app = App::new(Workbench::from_script(script).unwrap(), None);
    app.camera = Some(geo_app_core::view::Camera::STANDARD);
    app
}

fn id(app: &App, label: &str) -> Id {
    app.wb.construction().id(label).unwrap()
}

fn run(app: &mut App, job: &mut GifJob) -> Result<usize, String> {
    let mut frames = 0;
    while job.advance(app)? != Progress::Done {
        frames += 1;
    }
    Ok(frames)
}

/// The same colours, or near ones where the frame has more than fit.
fn assert_same(rendered: &Frame, read: &Frame) {
    assert_eq!((rendered.width, rendered.height), (read.width, read.height));
    let colors: HashSet<[u8; 3]> = rendered.pixels.iter().copied().collect();
    let allowed = if colors.len() <= 256 { 0 } else { 16 };
    for (i, (a, b)) in rendered.pixels.iter().zip(&read.pixels).enumerate() {
        let off = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(
            off <= allowed,
            "pixel {i}: {a:?} {b:?}, {} colours",
            colors.len()
        );
    }
}

#[test]
fn the_file_holds_the_rendered_frames() {
    let folder = Folder::new("frames");
    let target = folder.0.join("a.gif");
    let mut app = app(SCRIPT);
    let view = (240.0, 160.0);
    let before = app.wb.undo_depth();
    let mut job = GifJob::start(&mut app, "a", view, 500, true, &target, false).unwrap();
    // there and back: the slider oscillates
    assert_eq!(run(&mut app, &mut job), Ok(9));
    drop(job);
    assert_eq!(folder.files(), ["a.gif"]);
    // the slider stays at the last frame and nothing is an undo step
    let slider = id(&app, "a");
    let Value::Number(last) = app.wb.construction().value(slider) else {
        panic!()
    };
    assert_eq!(app.wb.undo_depth(), before);
    let read = decode(&std::fs::read(&target).unwrap());
    let mut renderer = ViewRenderer::new(view, area(&app, view));
    let values: Vec<f64> = app.wb.export_frames(slider).unwrap().collect();
    assert_eq!(values.last(), Some(&last));
    assert_eq!(values.len(), read.len());
    let mut pictures = HashSet::new();
    for (value, (frame, delay)) in values.iter().zip(&read) {
        app.wb.set_export_frame(slider, *value);
        let rendered = renderer.render(&mut app);
        assert_same(rendered, frame);
        assert_eq!(*delay, (500, 1));
        pictures.insert(rendered.pixels.clone());
    }
    assert_eq!(pictures.len(), 5, "every value has its picture");
}

#[test]
fn the_picture_shows_the_objects_where_the_view_has_them() {
    let mut app = app("A = (1, 1)\nB = (1, -1)\ns = Segment(A, B)");
    app.decor.axes = false;
    app.decor.grid = false;
    let a = id(&app, "A");
    app.wb.selected = Some(a);
    app.hovered = Some(a);
    let view = (200.0, 200.0);
    let mut renderer = ViewRenderer::new(view, area(&app, view));
    let plain = renderer.render(&mut app).clone();
    // 50 pixels a unit, the origin in the middle
    let at = |x: usize, y: usize| plain.pixels[y * 200 + x];
    assert_ne!(at(150, 100), [255; 3], "the segment");
    assert_ne!(at(150, 50), [255; 3], "the point A");
    assert_eq!(at(20, 20), [255; 3]);
    // the selection and the pointer are not part of the picture
    app.wb.selected = None;
    app.hovered = None;
    assert!(*renderer.render(&mut app) == plain);
}

#[test]
fn two_points_cut_the_picture_out() {
    let mut app = app("A = (1, 1)\nExport_1 = (-1, -1)\nExport_2 = (2, 1)\nb = 1");
    let view = (400.0, 300.0);
    let cut = area(&app, view);
    // 3 by 2 units at 50 pixels, and the two pixels of the reference
    assert_eq!((cut.width, cut.height), (152, 102));
    let mut renderer = ViewRenderer::new(view, cut);
    let picture = renderer.render(&mut app).clone();
    let whole = Area {
        x: 0.0,
        y: 0.0,
        width: 400,
        height: 300,
    };
    let full = ViewRenderer::new(view, whole).render(&mut app).clone();
    for y in 0..100 {
        for x in 0..150 {
            let inner = full.pixels[(y + 100) * 400 + x + 150];
            let cut = picture.pixels[y * 152 + x];
            // the rounding of a colour moves with the picture
            let off = cut.iter().zip(inner).map(|(a, b)| a.abs_diff(b)).max();
            assert!(off <= Some(2), "{x} {y}: {cut:?} {inner:?}");
        }
    }
}

#[test]
fn an_export_that_stops_leaves_no_file() {
    let folder = Folder::new("stopped");
    let target = folder.0.join("a.gif");
    let mut app = app(SCRIPT);
    let view = (60.0, 40.0);
    let mut job = GifJob::start(&mut app, "a", view, 10, false, &target, false).unwrap();
    job.advance(&mut app).unwrap();
    assert_eq!(folder.files(), ["a.gif.part"]);
    drop(job);
    assert!(folder.files().is_empty());
    // the slider goes away in the middle
    let mut job = GifJob::start(&mut app, "a", view, 10, false, &target, false).unwrap();
    job.advance(&mut app).unwrap();
    let slider = id(&app, "a");
    app.wb.delete(slider);
    assert!(run(&mut app, &mut job).is_err());
    drop(job);
    assert!(folder.files().is_empty());
}

#[test]
fn an_existing_file_is_not_replaced_from_the_window() {
    let folder = Folder::new("existing");
    let target = folder.0.join("a.gif");
    std::fs::write(&target, b"old").unwrap();
    let mut app = app(SCRIPT);
    let view = (60.0, 40.0);
    assert!(GifJob::start(&mut app, "a", view, 10, false, &target, false).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
    assert_eq!(folder.files(), ["a.gif"]);
}

#[test]
fn a_part_left_by_an_interrupted_export_is_named_or_taken_over() {
    let folder = Folder::new("stale");
    let target = folder.0.join("a.gif");
    let part = folder.0.join("a.gif.part");
    std::fs::write(&part, b"stale").unwrap();
    let mut app = app(SCRIPT);
    let view = (60.0, 40.0);
    let error = GifJob::start(&mut app, "a", view, 10, false, &target, false)
        .err()
        .unwrap();
    assert!(error.contains("a.gif.part"), "{error}");
    assert_eq!(std::fs::read(&part).unwrap(), b"stale");
    let mut job = GifJob::start(&mut app, "a", view, 10, false, &target, true).unwrap();
    run(&mut app, &mut job).unwrap();
    assert_eq!(folder.files(), ["a.gif"]);
    assert!(!decode(&std::fs::read(&target).unwrap()).is_empty());
}

#[test]
fn hostile_sliders_and_sizes_are_refused_without_a_file() {
    let folder = Folder::new("hostile");
    let target = folder.0.join("a.gif");
    for script in [
        "a = Slider(0, 1000000000, 1)",
        "a = Slider(0, 1, 0.0000000001)",
        "a = Slider(-10^300, 10^300, 1)",
        "a = 3",
        "A = (1, 1)",
        "a = Slider(0, 1, 0.5)\nExport_1 = (-10^6, -10^6)\nExport_2 = (10^6, 10^6)",
    ] {
        let mut app = app(script);
        let view = (60.0, 40.0);
        let job = GifJob::start(&mut app, "a", view, 10, false, &target, false);
        assert!(job.is_err(), "{script}");
        assert!(folder.files().is_empty(), "{script}");
    }
}

#[test]
fn the_command_line_writes_a_looping_file() {
    let folder = Folder::new("cli");
    let target = folder.0.join("a.gif");
    std::fs::write(&target, b"old").unwrap();
    let command = CommandLine {
        target: target.clone(),
        slider: "a".into(),
        delay: 20,
        repeat: true,
    };
    export(
        Workbench::from_script("a = Slider(0, 1, 0.5)\nA = (a, 1)").unwrap(),
        &command,
    )
    .unwrap();
    let bytes = std::fs::read(&target).unwrap();
    assert!(bytes.windows(11).any(|w| w == b"NETSCAPE2.0"));
    let read = decode(&bytes);
    assert_eq!(read.len(), 5);
    assert_eq!((read[0].0.width, read[0].0.height), (800, 600));
    assert_eq!(read[0].1, (20, 1));
    let missing = CommandLine {
        slider: "b".into(),
        ..command
    };
    assert!(export(Workbench::from_script("A = (1, 1)").unwrap(), &missing).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), bytes);
}

/// The dialog writes one frame a frame of the window and keeps what the
/// window shows as it is.
#[test]
fn the_dialog_exports_over_several_frames() {
    let folder = Folder::new("dialog");
    let target = folder.0.join("picture");
    let wb = Workbench::from_script(SCRIPT).unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 600.0), 1.0);
    h.frame(DT, vec![]);
    open(&mut h.app);
    let dialog = h.app.animation_export.as_mut().unwrap();
    assert_eq!(dialog.slider(), Some("a"));
    assert!(!dialog.repeat);
    dialog.path = target.display().to_string();
    dialog.delay = "0".into();
    for _ in 0..2 {
        h.frame(DT, vec![]);
    }
    let click = |h: &mut Headless, label: &str| {
        let button = h.widgets().into_iter().find(|w| w.label == label);
        let at = button.expect("the dialog has the button").rect.center();
        let press = crate::headless::press;
        let primary = egui::PointerButton::Primary;
        h.frame(
            DT,
            vec![egui::Event::PointerMoved(at), press(at, primary, true)],
        );
        h.frame(DT, vec![press(at, primary, false)]);
    };
    click(&mut h, "Eksportuj");
    let dialog = h.app.animation_export.as_mut().unwrap();
    assert!(dialog.error.is_some(), "a delay of 0 is refused");
    dialog.delay = "40".into();
    // the dialog moves with the message
    for _ in 0..3 {
        h.frame(DT, vec![]);
    }
    click(&mut h, "Eksportuj");
    for _ in 0..20 {
        h.frame(DT, vec![]);
    }
    let left = h.app.animation_export.as_ref();
    assert!(left.is_none(), "{:?}", left.map(|d| (d.progress, &d.error)));
    assert_eq!(folder.files(), ["picture.gif"]);
    let read = decode(&std::fs::read(target.with_extension("gif")).unwrap());
    assert_eq!(read.len(), 9);
    let view = h.graphics();
    assert_eq!(
        (read[0].0.width, read[0].0.height),
        (view.width() as usize, view.height() as usize)
    );
}

/// Not a check: writes a file to look at (`GEOKERNEL_GIF_SAMPLE`).
#[test]
fn a_sample_to_look_at() {
    let Some(path) = std::env::var_os("GEOKERNEL_GIF_SAMPLE") else {
        return;
    };
    let mut app = app(SCRIPT);
    let target = PathBuf::from(path);
    let mut job = GifJob::start(&mut app, "a", (600.0, 400.0), 500, true, &target, true).unwrap();
    run(&mut app, &mut job).unwrap();
}

#[test]
fn a_traced_object_stays_in_the_later_pictures() {
    let script = "a = Slider(0, 2, 0.5)\nA = (a, 1)";
    let view = (300.0, 200.0);
    let last = |traced: bool| {
        let mut app = app(script);
        if traced {
            app.wb.set_scripts_allowed(true);
            app.wb.run_command("SetTrace(A, true)").unwrap();
        }
        let slider = id(&app, "a");
        let area = area(&app, view);
        let mut renderer = ViewRenderer::new(view, area);
        for value in [0.0, 1.0, 2.0] {
            app.wb.set_export_frame(slider, value);
            renderer.render(&mut app);
        }
        renderer.render(&mut app).clone()
    };
    let (plain, traced) = (last(false), last(true));
    let t = geo_app_core::view::Camera::STANDARD.transform(300.0, 200.0);
    for x in [0.0, 1.0] {
        let (px, py) = t.world_to_screen(x, 1.0);
        let at = py as usize * plain.width + px as usize;
        assert_ne!(plain.pixels[at], traced.pixels[at], "{x}");
    }
    let (px, py) = t.world_to_screen(2.0, 1.0);
    let at = py as usize * plain.width + px as usize;
    assert_eq!(plain.pixels[at], traced.pixels[at]);
}
