//! The tools on the coordinate axes. `axis_recordings.txt` holds what
//! GeoGebra 112919f's `EuclidianController` did with the same clicks in a
//! view of 892 x 747 pixels, 50 pixels per unit, its origin at (446, 373.5).
//!
//! A row is `name|mode|axes|script|clicks|picked|objects|undo`. `axes` hides
//! an axis (`nox`, `noy`, `none`), puts the x-axis at y = 1 (`cross`), draws
//! its positive half alone (`pos`), or makes the x-axis (`nosel`) or the
//! object `g` (`plain_g`) one that cannot be selected. A click is `x,y`, with `@dx,dy`
//! moved by whole pixels, and with a last `t` made by a finger. `picked` is
//! what the tool holds after the last click (`*`: not compared), `objects`
//! are the new ones with the numbers they store (`line a b c`), else with
//! their text in the algebra view (`relation a b`: the relation dialog,
//! `ask A`: the dialog for the angle or the factor about `A`), `undo` is the
//! number of the undo steps.
//!
//! A row does not say whether a new point is bound to the axis under it.

use super::*;
use crate::describe::object_text;
use crate::geom::{Point, Rect};
use crate::options::Opt;
use crate::view::Camera;
use crate::workbench::Workbench;

const RECORDINGS: &str = include_str!("axis_recordings.txt");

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
        "3" => Tool::Parallel,
        "4" => Tool::Perpendicular,
        "5" => Tool::Intersect,
        "8" => Tool::Bisector,
        "9" => Tool::AngleBisector,
        "13" => Tool::Tangents,
        "14" => Tool::Relation,
        "19" => Tool::Midpoint,
        "29" => Tool::ReflectPoint,
        "30" => Tool::ReflectLine,
        "31" => Tool::Translate,
        "32" => Tool::Rotate,
        "33" => Tool::Dilate,
        "36" => Tool::Angle,
        "37" => Tool::VectorFromPoint,
        "38" => Tool::Distance,
        "44" => Tool::Polar,
        "46" => Tool::AngleFixed,
        "47" => Tool::Locus,
        "49" => Tool::Area,
        "50" => Tool::Slope,
        "53" => Tool::Compasses,
        "54" => Tool::ReflectCircle,
        "57" => Tool::Parabola,
        "58" => Tool::FitLine,
        "64" => Tool::RigidPolygon,
        "70" => Tool::VectorPolygon,
        "75" => Tool::Extremum,
        "76" => Tool::Roots,
        _ => panic!("no tool for mode {mode}"),
    }
}

/// The app with the objects of `script`, its axes as `axes` says.
fn app(script: &str, axes: &str, tool: Tool) -> App {
    let mut wb = Workbench::default();
    for line in script.split(';').filter(|line| !line.is_empty()) {
        wb.run_line(line).unwrap();
    }
    let mut app = App::new(wb, None);
    // the window measures the texts: these start at (5.8, -0.2) or (1.8, -0.2)
    let c = app.wb.construction();
    let texts = c.ids().filter(|&id| c.kind(id) == Kind::Text);
    let left = if script.contains("(1.8") {
        536.0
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
        "none" => &[(Opt::XShow, "false"), (Opt::YShow, "false")],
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
    let (pos, touch) = pixel(click);
    let reach = Reach::of(&app.metrics, touch);
    let press = app.press_tool(&view(), pos, &reach);
    app.release_tool(press, &view(), pos, &reach);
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
                Value::Point { x, y } => show("point", &[x, y]),
                Value::Line { a, b, c } => show("line", &[a, b, c]),
                Value::Number(value) => show("value", &[value]),
                _ => object_text(c, id),
            };
            format!("{} := {text}", c.label(id))
        })
        .collect()
}

fn picked(app: &App) -> String {
    let labels: Vec<&str> = app.tool.picks().iter().map(Pick::label).collect();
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
    let got = format!("{holds}|{}|{steps}", new.join(" ; "));
    let recorded = format!("{picks}|{made}|{undo}");
    if got != recorded {
        return Err(format!("{name}\n  recorded {recorded}\n  got      {got}"));
    }
    if steps > 0 && !asks {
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
        let bytes = app.wb.export_ggb(None).unwrap();
        let mut again = App::new(Workbench::default(), None);
        again.wb.load_bytes(&bytes, "axis.ggb").unwrap();
        if objects(&again) != after {
            return Err(format!("{name}: reopened {:?}", objects(&again)));
        }
    }
    Ok(())
}

/// Every click gives the objects, the picks and the undo steps that the
/// recording has; undo, redo and a saved file keep them.
#[test]
fn the_tools_take_the_axes_as_recorded() {
    let rows = RECORDINGS.lines().filter(|row| !row.starts_with('#'));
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

/// A tool of the document takes an axis where it wants a line
/// (`ModeMacro.macro`; recorded with the same tools and clicks).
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
    let made = "|A := point 2.00 3.00 ; f := line 0.00 1.00 -3.00";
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
}
