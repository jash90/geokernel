//! The tools on the coordinate axes. `axis_recordings.txt` (the tools that
//! take an axis), `axis_point_recordings.txt` (those that put a new point on
//! one) and `pick_recordings.txt` (clicks that hit several objects, with an
//! axis among them or without) hold what GeoGebra 112919f's
//! `EuclidianController` did with the same clicks in a view of 892 x 747
//! pixels, 50 pixels per unit, its origin at (446, 373.5).
//!
//! A row is `name|mode|axes|script|clicks|picked|objects|undo`. `axes` hides
//! an axis (`nox`, `noy`, `none`), puts the x-axis at y = 1 (`cross`), draws
//! its positive half alone (`pos`), makes the x-axis (`nosel`) or the object
//! `g` (`plain_g`) one that cannot be selected, or hides both axes and puts
//! new points on the grid (`grid`). A click is `x,y`, with `@dx,dy`
//! moved by whole pixels, and with a last `t` made by a finger;
//! `drag:from>to` drags from one to the other. `picked` is
//! what is selected after the last click (`*`: not compared; what a step left
//! in the tool is not selected, a later click shows it), `objects`
//! are the new ones with the numbers they store (`line a b c`), else with
//! their text in the algebra view (`relation a b`: the relation dialog,
//! `ask A`: the dialog for the angle or the factor about `A`), `undo` is the
//! number of the undo steps (`*`: not compared, a dialog is open). A point
//! says what holds it: `free`, `on` a path, `in` a region, `at` the crossing
//! of two objects (which of several, if its command says so; not compared
//! for the Intersect tool, whose rows name the two in alphabetical order).
//! The texts of the lengths were recorded in English, before their anchors.

use super::*;
use crate::describe::object_text;
use crate::geom::{Point, Rect};
use crate::options::Opt;
use crate::view::Camera;
use crate::workbench::Workbench;

const RECORDINGS: &str = include_str!("axis_recordings.txt");
const POINT_RECORDINGS: &str = include_str!("axis_point_recordings.txt");
const PICK_RECORDINGS: &str = include_str!("pick_recordings.txt");

fn view() -> ViewTransform {
    Camera {
        cx: 0.0,
        cy: 0.0,
        xscale: 50.0,
        yscale: 50.0,
    }
    .transform(892.0, 747.0)
}

fn tool_of(mode: &str) -> Tool {
    match mode {
        "1" => Tool::Point,
        "2" => Tool::Line,
        "3" => Tool::Parallel,
        "4" => Tool::Perpendicular,
        "5" => Tool::Intersect,
        "7" => Tool::Vector,
        "8" => Tool::Bisector,
        "9" => Tool::AngleBisector,
        "10" => Tool::Circle,
        "11" => Tool::Circle3,
        "12" => Tool::Conic5,
        "13" => Tool::Tangents,
        "14" => Tool::Relation,
        "15" => Tool::Segment,
        "16" => Tool::Polygon,
        "18" => Tool::Ray,
        "19" => Tool::Midpoint,
        "20" => Tool::CircularArc,
        "21" => Tool::CircularSector,
        "22" => Tool::CircumcircularArc,
        "23" => Tool::CircumcircularSector,
        "24" => Tool::Semicircle,
        "29" => Tool::ReflectPoint,
        "30" => Tool::ReflectLine,
        "31" => Tool::Translate,
        "32" => Tool::Rotate,
        "33" => Tool::Dilate,
        "34" => Tool::CircleRadius,
        "36" => Tool::Angle,
        "37" => Tool::VectorFromPoint,
        "38" => Tool::Distance,
        "44" => Tool::Polar,
        "45" => Tool::SegmentFixed,
        "46" => Tool::AngleFixed,
        "47" => Tool::Locus,
        "49" => Tool::Area,
        "50" => Tool::Slope,
        "51" => Tool::RegularPolygon,
        "53" => Tool::Compasses,
        "54" => Tool::ReflectCircle,
        "55" => Tool::Ellipse,
        "56" => Tool::Hyperbola,
        "57" => Tool::Parabola,
        "58" => Tool::FitLine,
        "64" => Tool::RigidPolygon,
        "65" => Tool::Polyline,
        "67" => Tool::AttachDetach,
        "70" => Tool::VectorPolygon,
        "72" => Tool::ComplexNumber,
        "75" => Tool::Extremum,
        "76" => Tool::Roots,
        "501" => Tool::PointOnObject,
        _ => panic!("no tool for mode {mode}"),
    }
}

/// The app with the objects of `script`, its axes as `axes` says.
fn app(script: &str, axes: &str, tool: Tool) -> App {
    let mut wb = Workbench::default();
    for line in script.split(';').filter(|line| !line.is_empty()) {
        wb.run_line(line).unwrap();
    }
    wb.set_view(view());
    let mut app = App::new(wb, None);
    // the window measures the texts: these start at y = -0.2
    let c = app.wb.construction();
    let texts = c.ids().filter(|&id| c.kind(id) == Kind::Text);
    let left = if script.contains("(1.8") {
        536.0
    } else if script.contains("(-0.2") {
        436.0
    } else {
        736.0
    };
    let place = Rect::from_min_max(Point::new(left, 367.0), Point::new(left + 60.0, 383.0));
    let rects = texts.map(|id| (id, place));
    *app.text_rects.borrow_mut() = rects.collect();
    let options: &[(Opt, &str)] = match axes {
        "" => &[],
        "nox" => &[(Opt::XShow, "false")],
        "noy" => &[(Opt::YShow, "false")],
        "none" | "grid" => {
            app.decor.axes = false;
            app.decor.grid = axes == "grid";
            if app.decor.grid {
                app.wb.set_option(Opt::PointCapturing, "2").unwrap();
            }
            &[]
        }
        "cross" => &[(Opt::XCross, "1")],
        "pos" => &[(Opt::XPositive, "true")],
        "nosel" => &[(Opt::XSelectable, "false")],
        "plain_g" => {
            let field = crate::properties::Field::Selectable;
            let line = ["g".to_owned()];
            app.wb.edit_property(&line, field, "false", None).unwrap();
            &[]
        }
        _ => panic!("no axes {axes}"),
    };
    for &(option, value) in options {
        app.wb.set_option(option, value).unwrap();
    }
    app.select_tool(tool);
    app
}

/// The pixel of a click, as the recorder rounds it, and whether a finger
/// makes it.
fn pixel(click: &str) -> ((f64, f64), bool) {
    let (click, touch) = match click.strip_suffix('t') {
        Some(rest) => (rest, true),
        None => (click, false),
    };
    let pair = |text: &str| -> (f64, f64) {
        let (x, y) = text.split_once(',').unwrap();
        (x.parse().unwrap(), y.parse().unwrap())
    };
    let (at, off) = click.split_once('@').unwrap_or((click, "0,0"));
    let ((x, y), (dx, dy)) = (pair(at), pair(off));
    let round = |v: f64| (v + 0.5).floor();
    (
        (round(446.0 + 50.0 * x) + dx, round(373.5 - 50.0 * y) + dy),
        touch,
    )
}

fn click(app: &mut App, click: &str) {
    let ends = click.strip_prefix("drag:").map(|ends| ends.split_once('>'));
    let (from, to) = ends.flatten().unwrap_or((click, click));
    let ((pos, touch), (end, _)) = (pixel(from), pixel(to));
    let reach = Reach::of(&app.metrics, touch);
    app.tool_press = Some(app.press_tool(&view(), pos, &reach));
    // the recorder moves the pointer half of the way, then to the end
    let half = ((pos.0 + end.0) / 2.0, (pos.1 + end.1) / 2.0);
    for at in [half, end] {
        app.observe_tool_pointer(at);
    }
    let press = app.tool_press.take().unwrap();
    app.release_tool(press, &view(), end, &reach);
}

/// What holds the point `id`, as a row writes it.
fn binding(app: &App, id: Id) -> String {
    use geo_kernel::{algo::path::PathDef, Def};
    let c = app.wb.construction();
    match c.def(id) {
        def if def.is_free() => return " free".to_owned(),
        Def::Path(PathDef::On { path }) => return format!(" on {}", c.label(path)),
        Def::Path(PathDef::InRegion { region }) => return format!(" in {}", c.label(region)),
        // GeoGebra's Roots tool names no crossing
        _ if app.tool.tool() == Tool::Roots => return String::new(),
        _ => {}
    }
    let call = app.wb.definition(c.label(id));
    match call.and_then(geo_kernel::script::split_call) {
        Some(("Intersect", mut args)) => {
            if app.tool.tool() == Tool::Intersect {
                args.truncate(2);
                args.sort_unstable();
            }
            // the start of a search by numbers is not compared
            args.retain(|arg| !arg.starts_with('('));
            format!(" at {}", args.join(" "))
        }
        _ => String::new(),
    }
}

/// The objects and their texts, in construction order.
fn objects(app: &App) -> Vec<String> {
    let c = app.wb.construction();
    c.ids()
        .filter(|&id| !c.label(id).starts_with(['0', '\0']))
        .map(|id| {
            let show = |name: &str, values: &[f64]| {
                let values = values.iter().map(|v| {
                    let rounded = (v * 100.0).round() / 100.0 + 0.0;
                    format!(" {rounded:.2}")
                });
                values.fold(name.to_owned(), |text, value| text + &value)
            };
            let text = match c.value(id) {
                Value::Undefined => "?".to_owned(),
                Value::Point { x, y } => show("point", &[x, y]) + &binding(app, id),
                Value::Line { a, b, c } => show("line", &[a, b, c]),
                Value::Number(value) => show("value", &[value]),
                _ => object_text(c, id),
            };
            format!("{} := {text}", c.label(id))
        })
        .collect()
}

/// The objects that a row says were made, with the captions of the texts
/// that `measure::single_pick` writes and in its order: the anchor of a text
/// comes before it.
fn made_here(made: &str) -> String {
    let captions = [
        ("Arc Length of ", "Długość łuku "),
        ("Circumference of ", "Obwód "),
        ("Perimeter of  ", "Obwód "),
        ("Perimeter of ", "Obwód "),
    ];
    let mut objects: Vec<String> = made.split(" ; ").map(str::to_owned).collect();
    for at in 0..objects.len() {
        if let Some((from, to)) = captions.iter().find(|(from, _)| objects[at].contains(from)) {
            objects[at] = objects[at].replace(from, to);
            objects.swap(at, at + 1);
        }
    }
    objects.join(" ; ")
}

/// What the tool shows as picked.
fn picked(app: &App) -> String {
    let labels: Vec<&str> = app.tool.highlighted_picks().map(Pick::label).collect();
    labels.join(" ")
}

/// Runs one recording; what differs, if anything.
fn check(row: &str) -> Result<(), String> {
    let fields: Vec<&str> = row.split('|').collect();
    let [name, mode, axes, script, clicks, picks, made, undo] = fields[..] else {
        panic!("{row}");
    };
    let mut app = app(script, axes, tool_of(mode));
    let before = objects(&app);
    let start = app.wb.undo_depth().0;
    for at in clicks.split(' ') {
        click(&mut app, at);
    }
    let after = objects(&app);
    let mut new: Vec<String> = after
        .iter()
        .filter(|object| !before.contains(object))
        .cloned()
        .collect();
    if !app.relation_labels.is_empty() {
        new.push(format!("relation {}", app.relation_labels.join(" ")));
    }
    let asks = app.tool.asking().is_some();
    if asks && matches!(app.tool.tool(), Tool::Rotate | Tool::Dilate) {
        let mut picks = app.tool.picks().iter();
        let center = picks.find(|pick| pick.kind() == Kind::Point).unwrap();
        new.push(format!("ask {}", center.label()));
    }
    let steps = app.wb.undo_depth().0 - start;
    let holds = if asks || picks == "*" {
        picks.to_owned()
    } else {
        picked(&app)
    };
    let steps = if undo == "*" { 0 } else { steps };
    let counted = if undo == "*" { "*" } else { &steps.to_string() };
    let got = format!("{holds}|{}|{counted}", new.join(" ; "));
    let recorded = format!("{picks}|{}|{undo}", made_here(made));
    if got != recorded {
        return Err(format!("{name}\n  recorded {recorded}\n  got      {got}"));
    }
    if steps > 0 && !asks {
        // an undo takes back the use of the tool first
        app.reset_tool();
        for _ in 0..steps {
            app.undo();
        }
        if objects(&app) != before {
            return Err(format!("{name}: undo gives {:?}", objects(&app)));
        }
        for _ in 0..steps {
            app.redo();
        }
        if objects(&app) != after {
            return Err(format!("{name}: redo gives {:?}", objects(&app)));
        }
        let shown = geo_import::export::View {
            size: [892, 747],
            origin: [446.0, 373.5],
            ..Default::default()
        };
        let bytes = app.wb.export_ggb(Some(shown)).unwrap();
        let mut again = App::new(Workbench::default(), None);
        again.wb.load_bytes(&bytes, "axis.ggb").unwrap();
        again.select_tool(app.tool.tool());
        // an attached point is saved after its path
        let sorted = |mut objects: Vec<String>| {
            objects.sort_unstable();
            objects
        };
        if sorted(objects(&again)) != sorted(after) {
            return Err(format!("{name}: reopened {:?}", objects(&again)));
        }
    }
    Ok(())
}

fn check_all(recordings: &str) {
    let rows = recordings.lines().filter(|row| !row.starts_with('#'));
    let wrong: Vec<String> = rows
        .filter_map(|row| {
            std::panic::catch_unwind(|| check(row))
                .unwrap_or_else(|_| Err(format!("{row}: panics")))
                .err()
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} rows differ\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Every click gives the objects, the picks and the undo steps that the
/// recording has; undo, redo and a saved file keep them.
#[test]
fn the_tools_take_the_axes_as_recorded() {
    check_all(RECORDINGS);
}

/// A new point on a shown axis is a point on it, at the origin and on
/// another object their crossing (`updateNewPoint`).
#[test]
fn new_points_are_put_on_the_axes_as_recorded() {
    check_all(POINT_RECORDINGS);
}

/// Where several objects are hit, a tool looks for one kind after the other,
/// with an axis at the same place and without.
#[test]
fn the_tools_ask_for_one_kind_after_the_other_as_recorded() {
    check_all(PICK_RECORDINGS);
}

/// A tool of the document takes an axis where it wants a line
/// (`ModeMacro.macro`; recorded with the same tools and clicks).
/// The tangent tool holds a line beside the function (recorded): deleting the
/// one leaves the other, and an undo gives that back, not the deletion.
#[test]
fn a_deleted_pick_leaves_the_others() {
    let mut app = app("g: y = x + 1;f(x) = 5 - x", "none", Tool::Tangents);
    ["4,1", "-2,-1"].iter().for_each(|at| click(&mut app, at));
    assert_eq!(picked(&app), "f g");
    app.delete_object(app.wb.construction().id("g").unwrap());
    app.drop_lost_picks();
    assert_eq!(picked(&app), "f");
    app.undo();
    assert!(app.tool.picks().is_empty());
    assert_eq!(app.wb.construction().id("g"), None);
}

#[test]
fn a_custom_tool_takes_an_axis_as_its_line() {
    let own = |lines: &[&str], inputs: &[&str], output: &str, script: &str, clicks: &str| {
        let mut wb = Workbench::default();
        for line in lines {
            wb.run_line(line).unwrap();
        }
        let owned = |labels: &[&str]| -> Vec<String> {
            labels.iter().map(|label| (*label).to_owned()).collect()
        };
        let texts = geo_import::tools::draft::Texts {
            command: "Made".into(),
            name: "Made".into(),
            show_in_toolbar: true,
            ..Default::default()
        };
        let draft = wb.tool_draft().unwrap();
        let tool = draft
            .create(&owned(inputs), &owned(&[output]), &texts, wb.custom_tools())
            .unwrap();
        let mut app = app(script, "", Tool::Move);
        app.wb.add_custom_tool(tool).unwrap();
        let uid = app.wb.custom_tools()[0].uid;
        app.select_tool(Tool::Custom(uid));
        let before = objects(&app);
        for at in clicks.split(' ') {
            click(&mut app, at);
        }
        let mut new = objects(&app);
        new.retain(|object| !before.contains(object));
        format!("{}|{}", picked(&app), new.join(" ; "))
    };
    let parallel = ["A=(1,1)", "g:y=x+3", "h=Line(A,g)"];
    let made = "|A := point 2.00 3.00 free ; f := line 0.00 1.00 -3.00";
    let line_first = |script, clicks| own(&parallel, &["g", "A"], "h", script, clicks);
    assert_eq!(own(&parallel, &["A", "g"], "h", "", "2,3 6,0"), made);
    assert_eq!(line_first("", "6,0 2,3"), made);
    assert_eq!(line_first("", "6,0@0,-20t 2,3t"), made);
    assert_eq!(line_first("", "0,0"), "|", "neither axis at the origin");
    assert_eq!(
        line_first("k: y = x - 2", "2,0"),
        "k|",
        "a line comes first"
    );
    assert_eq!(line_first("k: (x - 3)^2 + y^2 = 4", "5,0"), "xAxis|");
    let segment = ["g=Segment((0,0),(1,3))", "h=Midpoint(g)"];
    assert_eq!(own(&segment, &["g"], "h", "", "6,0"), "|");
    let lines = ["g:y=x", "h:y=2x+1", "A=Intersect(g,h)"];
    let crossing = |clicks| own(&lines, &["g", "h"], "A", "", clicks);
    assert_eq!(crossing("6,0 0,0"), "|A := point 0.00 0.00");
    assert_eq!(crossing("6,0 6,0 0,5"), "yAxis|", "a second click drops it");
    let middle = ["A=(1,1)", "B=(3,1)", "C=Midpoint(A,B)"];
    let of_points = |script, clicks| own(&middle, &["A", "B"], "C", script, clicks);
    assert_eq!(
        of_points("", "6,0@0,-20t 0,3"),
        "|A := point 6.00 0.00 on xAxis ; B := point 0.00 3.00 on yAxis ; \
         C := point 3.00 1.50",
        "a new point goes on the axis"
    );
    assert_eq!(
        of_points("g: y = x - 2", "2,0 0,0"),
        "|A := point 2.00 0.00 at g xAxis ; B := point 0.00 0.00 at xAxis yAxis ; \
         C := point 1.00 0.00"
    );
}

/// GeoGebra transforms an inequality, not the axis under it; the kernel
/// does not, so the click is lost, but it takes no axis either.
#[test]
fn an_inequality_is_not_mistaken_for_the_axis_it_covers() {
    let undone = |mode: &str, script: &str, clicks: &str, left: &str| {
        let mut app = app(script, "", tool_of(mode));
        let before = objects(&app);
        for at in clicks.split(' ') {
            click(&mut app, at);
        }
        assert_eq!(picked(&app), left, "{mode} {script} {clicks}");
        assert_eq!(objects(&app), before, "{mode} {script} {clicks}");
    };
    for mode in ["29", "30", "31", "32", "33", "54"] {
        undone(mode, "a: y < x", "4,0", "");
        undone(mode, "a: y < x", "0,0", "");
        undone(mode, "a: y < x", "-4,0", "xAxis");
    }
    undone("30", "a: y < x", "-4,0 4,0", "xAxis");
    undone("3", "a: y < x", "4,0", "xAxis");
}

/// A tangent of an arc that does not touch it waits for its name, as every
/// tangent that is not defined.
#[test]
fn the_tangent_tool_takes_an_arc_on_an_axis() {
    let arc = "c = CircularArc((3, 1), (3, -1), (5, 1));A = (-2, 3)";
    for (clicks, made) in [
        ("4.732,0 -4,0", "Tangent(xAxis, c)"),
        ("-4,0 4.732,0", "Tangent(xAxis, c)"),
        ("4.732,0 -2,3", "Tangent(A, c)"),
    ] {
        let mut app = app(arc, "", Tool::Tangents);
        for at in clicks.split(' ') {
            click(&mut app, at);
        }
        assert_eq!(app.wb.definition("f"), Some(made), "{clicks}");
        assert_eq!(app.wb.undo_depth().0, 3, "{clicks}");
    }
}

/// The corner of the touch square misses the sloping radius of d by
/// less than one pixel. GeoGebra takes c for the tangent.
#[test]
fn the_radius_of_a_sector_does_not_cover_the_circle_beside_it() {
    let mut a = app(
        "A = (-1, 4);B = (2, 0);C = (-7, 3);D = (4.4, 5.5);E = (5, 1);F = (-5, 0);G = (3, 0);\
         e = CircularSector(E, F, G);c = Circle((-1, 2), 3)",
        "",
        Tool::Slope,
    );
    click(&mut a, "-4.417,-2.510@14,6t");
    a.select_tool(Tool::CircularSector);
    for at in ["-4.650,-1.807@-1,4t", "1.812,0.953@2,2t", "-0.500,-1.000t"] {
        click(&mut a, at);
    }
    assert!(a.wb.construction().id("d").is_some());
    a.select_tool(Tool::Tangents);
    click(&mut a, "-1.766,-0.901t");
    assert_eq!(picked(&a), "c");
}

/// The radius of d differs from that of c by one rounding step. The
/// recorded second endpoint lies on their reflected copy, d'.
#[test]
fn a_semicircle_on_coincident_circles_uses_the_top_path() {
    let mut a = app("A = (5.8, -0.4);c = Circle(A, 1.5)", "none", Tool::Circle);
    let before = a.wb.undo_depth().0;
    click(&mut a, "5.800,-0.400@-1,2");
    click(&mut a, "5.680,1.095@2,4");
    a.select_tool(Tool::ReflectPoint);
    click(&mut a, "6.476,0.289@2,4t");
    click(&mut a, "5.800,-0.400@-8,-5t");
    a.select_tool(Tool::Semicircle);
    click(&mut a, "5.800,-0.400@9,-1t");
    click(&mut a, "6.476,0.289@2,1t");
    assert_eq!(picked(&a), "");
    assert_eq!(a.wb.undo_depth().0, before + 3);
    let c = a.wb.construction();
    let id = c.id("C").unwrap();
    assert_eq!(binding(&a, id), " on d'");
    let (x, y) = c.point(id).unwrap();
    assert!((x - 6.8981032113).hypot(y - 0.6218460438) < 1e-8);
    assert!(
        (c.arc(c.id("e").unwrap()).unwrap().arc_length() - 0.75 * std::f64::consts::PI).abs()
            < 1e-8
    );
    assert!(a.undo());
    assert!(a.wb.construction().id("C").is_none());
    assert!(a.redo());
    assert_eq!(a.wb.undo_depth().0, before + 3);
}
