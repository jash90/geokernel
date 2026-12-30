//! Click scenarios taken from GeoGebra's own controller tests
//! (`EuclidianControllerTest`, with the helpers of
//! `BaseEuclidianControllerTest`), ported for the tools the window has.
//!
//! Upstream clicks at pixel `(px, py)` of a view with 50 pixels per unit
//! and the origin at its top left corner; the world point is
//! `(px / 50, -py / 50)`. The upstream tests write their setup lines as
//! equations (`c: x^2 + y^2 = 25`); where the input row reads such a line
//! the port types it the same way, and expects the definition in the
//! window's own form. What is asserted is what the upstream test asserts:
//! which objects exist after the clicks (also between its halves, when it
//! checks there), in which order, where the points are, and the values it
//! prints (polygon areas, segment lengths, circles).
//!
//! Naming note: the objects are the upstream ones, but two labels differ
//! by construction. Upstream's regular polygon is `poly1` (its value
//! string is the area); the kernel's own label for the same object is
//! `q1`. Upstream's reflected circle `c'` keeps the equation form
//! (`x^2 + y^2 - 8x + 8y = -7`); the port asserts the same circle by
//! centre and radius.
//!
//! Scenarios the window cannot pass yet are listed in
//! `upstream-tool-gaps.toml` (with the upstream methods that have no tool
//! here at all); the test fails when a listed scenario starts passing and
//! when an unlisted one fails, like the t-pairs runner does.

use super::*;
use geo_kernel::kernel::Kind;
use geo_kernel::{ConicType, Value};

/// One click of an upstream test, in its pixels.
fn px(x: i32, y: i32) -> (f64, f64) {
    (x as f64 / 50.0, -(y as f64 / 50.0))
}

/// A drag of an upstream test, in its pixels: from and to.
type PixelDrag = ((i32, i32), (i32, i32));

/// A value the upstream test asserts besides the object list (its
/// `checkContent` strings).
enum Expected {
    /// A polygon's area (upstream prints the area as the polygon's value).
    Area(f64),
    /// A segment's length (upstream prints it as the segment's value).
    Length(f64),
    /// A circle, however it was built (`Circle(O, r)` or an equation).
    Circle { cx: f64, cy: f64, r: f64 },
}

/// A ported scenario: run its clicks with the tool and compare what the
/// construction holds afterwards.
struct Scenario {
    /// The upstream test method this comes from.
    name: &'static str,
    tool: Tool,
    /// Setup lines, the ported form of the upstream `t(...)` calls.
    script: &'static str,
    /// The upstream test holds the right button for its drags (`dragRWRight`).
    right_button: bool,
    /// Drags (the upstream box selections) before the clicks, in pixels.
    drags: &'static [PixelDrag],
    /// The tool the upstream test chooses once its drags are done
    /// (`setMode` in the middle of the test); `None` keeps `tool`.
    tool_after_drags: Option<Tool>,
    /// Places the upstream test only moves the pointer to, before its
    /// clicks (`moveMouseRW`, `wrapMouseMoved`), in pixels.
    hovers: &'static [(i32, i32)],
    /// The object the pointer must rest on after those moves (the upstream
    /// `getHighlightedgeos`).
    hovered: Option<&'static str>,
    clicks: &'static [(i32, i32)],
    /// Lines the upstream test types between its clicks (`t(...)` mid-test),
    /// given to the input row after `clicks`.
    mid_script: &'static str,
    /// The upstream test's clicks after those lines.
    second_clicks: &'static [(i32, i32)],
    /// What the number dialog is given after the last click (the upstream
    /// `prepareInput`), then confirmed with Enter.
    number: Option<&'static str>,
    /// What must hold between the two halves (the upstream `checkContent`
    /// in the middle of the test), checked like `expect`.
    mid_expect: Option<&'static [(&'static str, Kind, &'static str)]>,
    /// The objects the construction must hold: label, kind and definition.
    expect: &'static [(&'static str, Kind, &'static str)],
    /// The points among them, with their coordinates.
    points: &'static [(&'static str, f64, f64)],
    /// Values the upstream test also asserts.
    values: &'static [(&'static str, Expected)],
}

const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "deleteTool",
        tool: Tool::Delete,
        script: "a: x = 1\nb: y = -1\n",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50)],
        mid_script: "",
        second_clicks: &[(50, 50)],
        number: None,
        // Upstream checks `a: x = 1` between the clicks, nothing after.
        mid_expect: Some(&[("a", Kind::Line, "x = 1")]),
        expect: &[],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "mirrorAtPointTool",
        tool: Tool::ReflectPoint,
        script: "",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(0, 0), (100, 100)],
        // Upstream then types the circle and mirrors it at the same point.
        mid_script: "c: x^2 + y^2 = 25",
        second_clicks: &[(150, 200), (100, 100)],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(0, 0)"),
            ("B", Kind::Point, "(2, -2)"),
            ("A'", Kind::Point, "Reflect(A, B)"),
            ("c", Kind::Conic, "x^2 + y^2 = 25"),
            ("c'", Kind::Conic, "Reflect(c, B)"),
        ],
        points: &[("A'", 4.0, -4.0)],
        values: &[(
            "c'",
            Expected::Circle {
                cx: 4.0,
                cy: -4.0,
                r: 5.0,
            },
        )],
    },
    Scenario {
        name: "mirrorAtLineTool",
        tool: Tool::ReflectLine,
        script: "f: x - y = 4\n",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(0, 0), (100, 100)],
        mid_script: "c: x^2 + y^2 = 25",
        second_clicks: &[(150, 200), (100, 100)],
        number: None,
        mid_expect: None,
        expect: &[
            ("f", Kind::Line, "x - y = 4"),
            ("A", Kind::Point, "(0, 0)"),
            ("A'", Kind::Point, "Reflect(A, f)"),
            ("c", Kind::Conic, "x^2 + y^2 = 25"),
            ("c'", Kind::Conic, "Reflect(c, f)"),
        ],
        points: &[("A'", 4.0, -4.0)],
        values: &[(
            "c'",
            Expected::Circle {
                cx: 4.0,
                cy: -4.0,
                r: 5.0,
            },
        )],
    },
    Scenario {
        name: "rotateByAngleToolPointToExistingPoint",
        tool: Tool::Rotate,
        script: "A = (1, -1)\nB = (2, -2)\n",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50), (100, 100)],
        mid_script: "",
        second_clicks: &[],
        number: Some("180°"),
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, -1)"),
            ("B", Kind::Point, "(2, -2)"),
            ("A'", Kind::Point, "Rotate(A, -180°, B)"),
        ],
        points: &[("A'", 3.0, -3.0)],
        values: &[],
    },
    Scenario {
        name: "regularPolygonTool",
        tool: Tool::RegularPolygon,
        script: "",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(100, 100), (0, 0)],
        mid_script: "",
        second_clicks: &[],
        number: Some("4"),
        mid_expect: None,
        // `q1` is upstream's `poly1`, the same square.
        expect: &[
            ("A", Kind::Point, "(2, -2)"),
            ("B", Kind::Point, "(0, 0)"),
            ("q1", Kind::Polygon, "Polygon(A, B, 4)"),
            ("C", Kind::Point, "Polygon(A, B, 4)"),
            ("D", Kind::Point, "Polygon(A, B, 4)"),
            ("f", Kind::Segment, "Polygon(A, B, 4)"),
            ("g", Kind::Segment, "Polygon(A, B, 4)"),
            ("h", Kind::Segment, "Polygon(A, B, 4)"),
            ("i", Kind::Segment, "Polygon(A, B, 4)"),
        ],
        points: &[("C", -2.0, -2.0), ("D", 0.0, -4.0)],
        // Upstream asserts the area 8 and every side 2.82843.
        values: &[
            ("q1", Expected::Area(8.0)),
            ("f", Expected::Length(2.8284271247461903)),
            ("g", Expected::Length(2.8284271247461903)),
            ("h", Expected::Length(2.8284271247461903)),
            ("i", Expected::Length(2.8284271247461903)),
        ],
    },
    Scenario {
        name: "mirrorAtCircleTool",
        // Upstream types the circle as the equation `c: x^2 + y^2 = 8`;
        // the input row reads that equation, but the reflect-at-circle
        // tool picks a `Circle(O, r)` object only (a conic circle is
        // pickable by the compasses tool alone), so the port builds the
        // same circle with the command.
        tool: Tool::ReflectCircle,
        script: "O = (0,0)\nr = 2.8284271247461903\nc = Circle(O, r)\nA = (1,-1)\n",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50), (100, 100)],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("O", Kind::Point, "(0,0)"),
            ("r", Kind::Number, "2.8284271247461903"),
            ("c", Kind::Circle, "Circle(O, r)"),
            ("A", Kind::Point, "(1,-1)"),
            ("A'", Kind::Point, "Reflect(A, c)"),
        ],
        points: &[("A'", 4.0, -4.0)],
        // Upstream asserts the circle by its equation; the value is the
        // same circle.
        values: &[(
            "c",
            Expected::Circle {
                cx: 0.0,
                cy: 0.0,
                r: 2.8284271247461903,
            },
        )],
    },
    Scenario {
        name: "rotateByAngleToolMultiplePointsToExistingPoint",
        tool: Tool::Rotate,
        script: "A = (1, -1)\nB = (2, -1)\nC = (2, -2)\n",
        drags: &[((25, 25), (125, 75))],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(100, 100)],
        mid_script: "",
        second_clicks: &[],
        number: Some("180°"),
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, -1)"),
            ("B", Kind::Point, "(2, -1)"),
            ("C", Kind::Point, "(2, -2)"),
            ("A'", Kind::Point, "Rotate(A, -180°, C)"),
            ("B'", Kind::Point, "Rotate(B, -180°, C)"),
        ],
        points: &[("A'", 3.0, -3.0), ("B'", 2.0, -3.0)],
        values: &[],
    },
    Scenario {
        name: "rotateByAngleToolMultiplePointsToNewPoint",
        tool: Tool::Rotate,
        script: "A = (1, -1)\nB = (3, -2)\n",
        drags: &[((25, 25), (175, 125))],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(150, 150)],
        mid_script: "",
        second_clicks: &[],
        number: Some("270°"),
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, -1)"),
            ("B", Kind::Point, "(3, -2)"),
            ("C", Kind::Point, "(3, -3)"),
            ("A'", Kind::Point, "Rotate(A, -270°, C)"),
            ("B'", Kind::Point, "Rotate(B, -270°, C)"),
        ],
        points: &[("A'", 1.0, -5.0), ("B'", 2.0, -3.0)],
        values: &[],
    },
    Scenario {
        name: "rotateByAngleToolObjectToExistingPoint",
        tool: Tool::Rotate,
        script: "t1 = Polygon((1,-1),(2,-2),(1,-2))\nA = (3, -3)\n",
        drags: &[],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(60, 80), (150, 150)],
        mid_script: "",
        second_clicks: &[],
        number: Some("270°"),
        mid_expect: None,
        // The typed angle is unnamed (`DialogManager.rotateObject`).
        expect: &[
            ("t1", Kind::Polygon, "Polygon((1,-1),(2,-2),(1,-2))"),
            ("f", Kind::Segment, "Segment((1,-1), (2,-2), t1)"),
            ("g", Kind::Segment, "Segment((2,-2), (1,-2), t1)"),
            ("h", Kind::Segment, "Segment((1,-2), (1,-1), t1)"),
            ("A", Kind::Point, "(3, -3)"),
            ("t1'", Kind::Polygon, "Rotate(t1, -270°, A)"),
        ],
        points: &[],
        // Upstream asserts both polygons' area 0.5.
        values: &[("t1", Expected::Area(0.5)), ("t1'", Expected::Area(0.5))],
    },
    Scenario {
        name: "rotateByAngleToolMultipleObjectsToNewPoint",
        tool: Tool::Rotate,
        script: "c = Circle((1, -1), 0.5)\nd = Circle((3, -1), 0.5)\nA = (2, -2)\n",
        drags: &[((10, 10), (190, 80))],
        right_button: false,
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(100, 100)],
        mid_script: "",
        second_clicks: &[],
        number: Some("180°"),
        mid_expect: None,
        expect: &[
            ("c", Kind::Circle, "Circle((1, -1), 0.5)"),
            ("d", Kind::Circle, "Circle((3, -1), 0.5)"),
            ("A", Kind::Point, "(2, -2)"),
            ("c'", Kind::Circle, "Rotate(c, -180°, A)"),
            ("d'", Kind::Circle, "Rotate(d, -180°, A)"),
        ],
        points: &[],
        // Upstream asserts both image circles by their equations.
        values: &[
            (
                "c'",
                Expected::Circle {
                    cx: 3.0,
                    cy: -3.0,
                    r: 0.5,
                },
            ),
            (
                "d'",
                Expected::Circle {
                    cx: 1.0,
                    cy: -3.0,
                    r: 0.5,
                },
            ),
        ],
    },
    // `FitLineToolTest`: the points go into an unnamed list in the line's
    // definition (`fitLine` wraps them with `wrapInList`), so the content
    // is the points and the line.
    Scenario {
        name: "fitLineToolSelectionRectangle",
        tool: Tool::FitLine,
        script: "A = (2, -2)\nB = (3, -5)\nC = (4, -8)\n",
        right_button: false,
        drags: &[((50, 50), (500, 500))],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(2, -2)"),
            ("B", Kind::Point, "(3, -5)"),
            ("C", Kind::Point, "(4, -8)"),
            ("f", Kind::Line, "FitLine({A, B, C})"),
        ],
        points: &[],
        values: &[],
    },
    Scenario {
        // Upstream right-drags a rectangle in the move mode, which selects
        // the three points, then chooses the fit line mode: a rectangle
        // still drawn is the input of the mode that takes rectangles
        // (`usesSelectionRectangleAsInput`).
        name: "fitLineForPointsSelectedBeforeModeChange",
        tool: Tool::Move,
        script: "A = (2, -2)\nB = (3, -5)\nC = (4, -8)\n",
        right_button: true,
        drags: &[((50, 50), (500, 500))],
        tool_after_drags: Some(Tool::FitLine),
        hovers: &[],
        hovered: None,
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(2, -2)"),
            ("B", Kind::Point, "(3, -5)"),
            ("C", Kind::Point, "(4, -8)"),
            ("f", Kind::Line, "FitLine({A, B, C})"),
        ],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolTwoPointsByClick",
        tool: Tool::FitLine,
        script: "A = (1, -1)\nB = (2, -3)\n",
        right_button: false,
        drags: &[],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50), (100, 150)],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, -1)"),
            ("B", Kind::Point, "(2, -3)"),
            ("f", Kind::Line, "FitLine({A, B})"),
        ],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolTwoPointsBySelectionRectangle",
        tool: Tool::FitLine,
        script: "A = (1, -1)\nB = (2, -3)\n",
        right_button: false,
        drags: &[((25, 25), (125, 175))],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, -1)"),
            ("B", Kind::Point, "(2, -3)"),
            ("f", Kind::Line, "FitLine({A, B})"),
        ],
        points: &[],
        values: &[],
    },
    Scenario {
        // Upstream hands the list to the controller as a hit (`processHits`),
        // as the algebra view's selection would; a click on one of the
        // points the list draws hits the list here (`DrawList.hit`), once
        // the list is shown.
        name: "fitLineToolPointListSelection",
        tool: Tool::FitLine,
        script: "l = {(1, -1), (2, -3), (3, -5)}\nSetVisibleInView(l, 1, true)\n",
        right_button: false,
        drags: &[],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50)],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("l", Kind::List, "{(1, -1), (2, -3), (3, -5)}"),
            ("f", Kind::Line, "FitLine(l)"),
        ],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolSinglePointDoesNotCreateLine",
        tool: Tool::FitLine,
        script: "A = (1, -1)\n",
        right_button: false,
        drags: &[],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50)],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[("A", Kind::Point, "(1, -1)")],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolSinglePointSelectionRectangleDoesNotCreateLine",
        tool: Tool::FitLine,
        script: "A = (1, -1)\n",
        right_button: false,
        drags: &[((25, 25), (75, 75))],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[("A", Kind::Point, "(1, -1)")],
        points: &[],
        values: &[],
    },
    Scenario {
        // The pointer over the point highlights it and makes nothing.
        name: "fitLineToolPointPreviewDoesNotCreateLine",
        tool: Tool::FitLine,
        script: "A = (1, -1)\n",
        right_button: false,
        drags: &[],
        tool_after_drags: None,
        hovers: &[(50, 50)],
        hovered: Some("A"),
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[("A", Kind::Point, "(1, -1)")],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolSelectionRectangleIgnoresNonPoints",
        tool: Tool::FitLine,
        script: "A = (1, -1)\nB = (2, -3)\nC = (3, -5)\nc: (x - 2)^2 + (y + 3)^2 = 0.25\n",
        right_button: false,
        drags: &[((25, 25), (175, 275))],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, -1)"),
            ("B", Kind::Point, "(2, -3)"),
            ("C", Kind::Point, "(3, -5)"),
            ("c", Kind::Conic, "(x - 2)^2 + (y + 3)^2 = 0.25"),
            ("f", Kind::Line, "FitLine({A, B, C})"),
        ],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolEmptyClickDoesNothing",
        tool: Tool::FitLine,
        script: "",
        right_button: false,
        drags: &[],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(100, 100)],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[],
        points: &[],
        values: &[],
    },
    Scenario {
        name: "fitLineToolUnsupportedObjectDoesNothing",
        tool: Tool::FitLine,
        script: "g: y = -1\n",
        right_button: false,
        drags: &[],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[(50, 50)],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[("g", Kind::Line, "y = -1")],
        points: &[],
        values: &[],
    },
    // `FitTests.testFitLineRectangleSelectionForTwoPoints`: a rectangle
    // around the two points (the upstream one covers its whole view, whose
    // origin is not the top left corner there) makes a line.
    Scenario {
        name: "testFitLineRectangleSelectionForTwoPoints",
        tool: Tool::FitLine,
        script: "A = (1, 1)\nB = (2, 1)\n",
        right_button: false,
        drags: &[((-50, -100), (150, 0))],
        tool_after_drags: None,
        hovers: &[],
        hovered: None,
        clicks: &[],
        mid_script: "",
        second_clicks: &[],
        number: None,
        mid_expect: None,
        expect: &[
            ("A", Kind::Point, "(1, 1)"),
            ("B", Kind::Point, "(2, 1)"),
            ("f", Kind::Line, "FitLine({A, B})"),
        ],
        points: &[],
        values: &[],
    },
];

/// Runs a scenario and reports every difference from its expectations.
fn run(s: &Scenario, h: &mut Harness<'_, App>) -> Vec<String> {
    h.state_mut().tool.set_tool(s.tool);
    for &((x1, y1), (x2, y2)) in s.drags {
        let (from, to) = (px(x1, y1), px(x2, y2));
        drag_button(
            h,
            world(from.0, from.1),
            world(to.0, to.1),
            if s.right_button {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            },
        );
    }
    if let Some(tool) = s.tool_after_drags {
        h.state_mut().select_tool(tool);
        h.run();
    }
    for &(x, y) in s.hovers {
        let at = px(x, y);
        moved(h, world(at.0, at.1));
        h.run();
    }
    let mut diff = Vec::new();
    if let Some(label) = s.hovered {
        let hovered = h
            .state()
            .hovered
            .map(|id| h.state().wb.construction().label(id).to_owned());
        if hovered.as_deref() != Some(label) {
            diff.push(format!(
                "{}: the pointer rests on {hovered:?}, expected `{label}`",
                s.name
            ));
        }
    }
    for &(x, y) in s.clicks {
        click(h, world(px(x, y).0, px(x, y).1));
    }
    for line in s.mid_script.lines() {
        h.state_mut().input = line.into();
        h.state_mut().submit_input();
        // Upstream evaluates the line through the API (`t`): no input bar
        // keeps the focus and no on-screen keyboard shrinks the view.
        h.state_mut().focus_input = false;
        h.state_mut().keyboard.open = false;
        h.run();
    }
    if let Some(mid) = s.mid_expect {
        diff.extend(expect_diff(s, h, mid));
    }
    for &(x, y) in s.second_clicks {
        click(h, world(px(x, y).0, px(x, y).1));
    }
    if let Some(text) = s.number {
        assert!(
            h.state().tool.asking().is_some(),
            "{}: the number dialog did not open",
            s.name
        );
        // Upstream's headless dialog rotates clockwise
        // (`DialogManagerNoGui.getClockwise()`).
        if h.state().tool.tool() == Tool::Rotate {
            h.get_by_role_and_label(
                egui::accesskit::Role::RadioButton,
                "zgodnie z ruchem wskazówek zegara",
            )
            .click();
            h.run();
        }
        h.state_mut().number_text = text.into();
        h.key_press(egui::Key::Enter);
        h.run();
    }
    diff.extend(expect_diff(s, h, s.expect));
    let app = h.state();
    let c = app.wb.construction();
    for &(label, x, y) in s.points {
        let Some(id) = c.id(label) else {
            continue; // reported by the label list above
        };
        let name = s.name;
        let Value::Point { x: ax, y: ay } = c.value(id) else {
            diff.push(format!("{name}: `{label}` is not a point"));
            continue;
        };
        if (ax - x).abs() > 1e-9 || (ay - y).abs() > 1e-9 {
            diff.push(format!(
                "{name}: `{label}` is ({ax}, {ay}), expected ({x}, {y})",
                name = s.name
            ));
        }
    }
    for (label, want) in s.values {
        let name = s.name;
        let Some(id) = c.id(label) else {
            diff.push(format!(
                "{name}: `{label}` does not exist for its value check"
            ));
            continue;
        };
        if let Some(got) = value_diff(c, id, want) {
            diff.push(format!("{name}: `{label}` is {got}"));
        }
    }
    diff
}

/// The label, kind and definition checks of `expect` (and `mid_expect`).
fn expect_diff(
    s: &Scenario,
    h: &Harness<'_, App>,
    want: &[(&'static str, Kind, &'static str)],
) -> Vec<String> {
    let mut diff = Vec::new();
    let app = h.state();
    let c = app.wb.construction();
    // Upstream's `getAllObjectNames()`: the unnamed helper objects (a list
    // a tool makes inside a definition) are not among the objects.
    let labels: Vec<String> = c
        .ids()
        .map(|id| c.label(id).to_owned())
        .filter(|label| !label.starts_with('\0'))
        .collect();
    let wanted: Vec<&str> = want.iter().map(|(l, _, _)| *l).collect();
    if labels.iter().map(String::as_str).collect::<Vec<_>>() != wanted {
        diff.push(format!(
            "{}: objects are {labels:?}, expected {wanted:?}",
            s.name
        ));
    }
    for (label, kind, def) in want {
        let Some(id) = c.id(label) else {
            continue; // reported by the label list above
        };
        let name = s.name;
        if c.kind(id) != *kind {
            diff.push(format!(
                "{name}: `{label}` is a {}, expected {kind:?}",
                c.kind(id)
            ));
        }
        let actual = app.wb.shown_definition(label);
        if actual.as_deref() != Some(*def) {
            diff.push(format!("{name}: `{label}` is {actual:?}, expected `{def}`"));
        }
    }
    diff
}

/// How the object behind `id` differs from `want`, `None` when it agrees.
fn value_diff(c: &geo_kernel::Construction, id: geo_kernel::Id, want: &Expected) -> Option<String> {
    let value = c.value(id);
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9;
    let agrees = match (want, &value) {
        // `GeoPolygon.getArea` is the unsigned area.
        (Expected::Area(a), Value::Polygon { area }) => close(area.abs(), *a),
        (Expected::Length(l), Value::Segment { x1, y1, x2, y2 }) => {
            close((x2 - x1).hypot(y2 - y1), *l)
        }
        (
            Expected::Circle { cx, cy, r },
            Value::Circle {
                cx: x,
                cy: y,
                r: rr,
            },
        ) => close(*x, *cx) && close(*y, *cy) && close(*rr, *r),
        // A circle the input row read from an equation is a conic.
        (Expected::Circle { cx, cy, r }, _) => c.conic(id).is_some_and(|d| {
            d.ty == ConicType::Circle
                && close(d.midpoint[0], *cx)
                && close(d.midpoint[1], *cy)
                && close(d.half_axes[0], *r)
        }),
        _ => false,
    };
    (!agrees).then(|| format!("{value:?}"))
}

/// The gaps file: `[[gap]]` entries name a ported scenario that must keep
/// disagreeing (stale when it passes); `[[missing]]` entries list the
/// upstream methods whose tool the window does not have at all — an audit
/// list, so a scenario is either ported, a gap, or a missing tool, never
/// silently dropped.
#[derive(serde::Deserialize)]
struct GapsFile {
    #[serde(default)]
    gap: Vec<ToolGap>,
    #[serde(default)]
    missing: Vec<MissingTool>,
    #[serde(default)]
    forced: Vec<MissingTool>,
}

#[derive(serde::Deserialize)]
struct ToolGap {
    id: String,
    #[allow(dead_code)]
    category: String,
    reason: String,
}

#[derive(serde::Deserialize)]
struct MissingTool {
    method: String,
    #[allow(dead_code)]
    tool: String,
    reason: String,
}

const GAPS_FILE: &str = include_str!("upstream-tool-gaps.toml");

#[test]
fn ported_controller_scenarios_hold() {
    let gaps: GapsFile = toml::from_str(GAPS_FILE).unwrap_or_else(|e| panic!("{e}"));
    for entry in &gaps.forced {
        assert!(
            entry.reason.starts_with("Forced: "),
            "`{}` needs a `Forced:` reason",
            entry.method
        );
    }
    let mut failures = Vec::new();
    for s in SCENARIOS {
        let listed = gaps.gap.iter().find(|g| g.id == s.name);
        // A scenario may hit a bug that panics the window (a stale id in
        // the paint); that counts as a difference too, silently.
        let mut h = harness(s.script);
        // `BaseEuclidianControllerTest` hides the axes, which the tools hit
        h.state_mut().decor.axes = false;
        let quiet = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let diff = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(s, &mut h)))
            .unwrap_or_else(|_| vec![format!("{}: the scenario panics the window", s.name)]);
        std::panic::set_hook(quiet);
        match listed {
            None => failures.extend(diff),
            Some(gap) => {
                if diff.is_empty() {
                    failures.push(format!(
                        "stale tool gap `{}` ({}): the scenario now passes, remove the entry",
                        gap.id, gap.reason
                    ));
                }
            }
        }
    }
    for gap in &gaps.gap {
        if !SCENARIOS.iter().any(|s| s.name == gap.id) {
            failures.push(format!(
                "tool gap `{}` matches no ported scenario; either port it or \
                 move it to the missing-tools section",
                gap.id
            ));
        }
    }
    let passing = SCENARIOS.len() - gaps.gap.len();
    println!(
        "upstream tool scenarios: {} ported, {passing} pass, {} gaps, {} upstream methods with no tool here, {} of Notes tools",
        SCENARIOS.len(),
        gaps.gap.len(),
        gaps.missing.len(),
        gaps.forced.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `EuclidianControllerTest.penTool`: a drag of the pen makes `stroke1` in
/// the pen colour (`EuclidianPen.getPenColor`, `NEUTRAL_900`).
#[test]
fn pen_tool_draws_a_stroke_in_the_pen_colour() {
    let mut h = harness("");
    h.state_mut().tool.set_tool(Tool::PenStroke);
    let (from, to) = (px(0, 0), px(50, 50));
    drag_button(
        &mut h,
        world(from.0, from.1),
        world(to.0, to.1),
        PointerButton::Primary,
    );
    let app = h.state();
    let c = app.wb.construction();
    let id = c.id("stroke1").expect("stroke1");
    assert_eq!(c.kind(id), Kind::PenStroke);
    assert_eq!(
        app.wb
            .property_value(id, geo_app_core::properties::Field::Color)
            .to_uppercase(),
        "#1C1C1F"
    );
}
