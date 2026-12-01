"""GGBScript: the scripting commands that change the graphics view and the
selection.

The step `look` without a label records the named fields of the first view,
800 x 600 pixels large with the origin at (215, 315) and 50 pixels per unit.
"""

from caselib import Cases
from scriptlib import click, look_at_view, run, script

cases = Cases("scriptviews")

VIEW = ("origin", "scale")
OBJECTS = [
    "A = (1, 2)",
    "B = (4, 6)",
    "s = Segment(A, B)",
    "a = Slider(0, 10)",
    "t = \"text\"",
    "b = true",
]


def each(*lines):
    steps = []
    for line in lines:
        steps += [run(line), look_at_view(*VIEW)]
    return steps


cases.case("zoom", OBJECTS, [
    look_at_view(*VIEW),
    script("A", "click", "ZoomIn(2)"),
    click("A"),
    look_at_view(*VIEW),
] + each(
    "ZoomIn(0.5)",
    "ZoomIn(2, A)",
    "ZoomIn(0, A)",
    "ZoomOut(4)",
    "ZoomOut(0.5, (2, 1))",
    "ZoomIn(-2)",
    "ZoomIn()",
    "ZoomIn(a + 3)",
    "ZoomIn(0)",
    "ZoomOut(0)",
    "ZoomIn(\"x\")",
    "ZoomIn(b)",
    "ZoomIn(s)",
    "ZoomIn(2, 3)",
    "ZoomIn(A, 2)",
    "ZoomOut(2, t)",
    "ZoomOut()",
    "ZoomIn(1, 2, 3)",
    "ZoomIn(?)",
))

cases.case("bounds", OBJECTS, each(
    "ZoomIn(-2, -1, 6, 5)",
    "ZoomIn(0, 0, 8, 2)",
    "ZoomIn(1, 1, 0, 0)",
    "ZoomIn(1, 1, 1, 3)",
    "ZoomIn(?, 1, 2, 3)",
    "ZoomIn(1, 2, t, 3)",
    "ZoomIn(0, 0, 4, 3)",
    "ZoomIn()",
    "ZoomIn(0, 0, 16, 12)",
    "ZoomIn(0, 0, 0, 1, 1, 1)",
    "ZoomIn(0, 0, 0, 1, 1, t)",
    "Pan(10, 20)",
))

cases.case("limits", OBJECTS, each(
    "ZoomIn(1000000)",
    "ZoomIn()",
    "ZoomOut(1000000)",
    "ZoomIn()",
))

cases.case("pan", OBJECTS, [
    script("A", "click", "Pan(10, 20)\nPan(5.9, -5.9)"),
    click("A"),
    look_at_view(*VIEW),
    run("Pan(100, 0)"),
    look_at_view(*VIEW),
    {"action": "undo"},
    look_at_view(*VIEW),
    {"action": "redo"},
    look_at_view(*VIEW),
] + each(
    "CenterView(A)",
    "CenterView((-3, 2.5))",
    "CenterView(s)",
    "CenterView()",
    "CenterView(1, 2)",
    "Pan(1)",
    "Pan(t, 1)",
    "Pan(1, b)",
    "Pan(1, 2, 3)",
    "Pan(1, 2, t)",
    "Pan(1, 2, 3, 4)",
))

cases.case("ratio", OBJECTS, each(
    "SetAxesRatio(1, 2)",
    "SetAxesRatio(2, 1)",
    "SetAxesRatio(3, 5)",
    "Pan(30, 40)",
    "SetAxesRatio(1, 3, 2)",
    "ZoomIn(2)",
    "SetAxesRatio(1, 1)",
    "SetAxesRatio(0, 1)",
    "SetAxesRatio(1, 0)",
    "SetAxesRatio(-1, 2)",
    "SetAxesRatio(t, 1)",
    "SetAxesRatio(1, b)",
    "SetAxesRatio(1, 2, t)",
    "SetAxesRatio(1)",
    "SetAxesRatio(1, 2)",
    "ZoomIn()",
))

cases.case("decor", OBJECTS, [
    look_at_view("axes", "grid"),
    script("A", "click", "ShowAxes(false)\nShowGrid(true)"),
    click("A"),
    look_at_view("axes", "grid"),
    run("ShowGrid(false)"),
    look_at_view("axes", "grid"),
    {"action": "undo"},
    look_at_view("axes", "grid"),
    {"action": "redo"},
    look_at_view("axes", "grid"),
    run("ShowAxes()"),
    look_at_view("axes", "grid"),
    run("ShowGrid()"),
    look_at_view("axes", "grid"),
    run("ShowAxes(1, false)"),
    look_at_view("axes", "grid"),
    run("ShowGrid(1, false)"),
    look_at_view("axes", "grid"),
    run("ShowAxes(b)"),
    look_at_view("axes", "grid"),
    run("ShowAxes(2, false)"),
    run("ShowGrid(7, true)"),
    look_at_view("axes", "grid"),
    run("ShowAxes(1)"),
    run("ShowAxes(t, true)"),
    run("ShowAxes(1, 2)"),
    run("ShowAxes(1, true, 2)"),
    run("ShowGrid(t)"),
    run("ShowGrid(1, t)"),
    run("ShowGrid(b, b, b)"),
    look_at_view("axes", "grid"),
])

cases.case("active", OBJECTS, [
    run("SetActiveView(1)"),
    run("SetActiveView(\"G\")"),
    run("SetActiveView(b)"),
    run("SetActiveView(A)"),
    run("SetActiveView()"),
    run("SetActiveView(1, 2)"),
])

cases.case("select", OBJECTS, [
    script("A", "click", "SelectObjects(A, s)"),
    click("A"),
    look_at_view("selected"),
    run("SelectObjects(B)"),
    look_at_view("selected"),
    run("SelectObjects(B, B, a)"),
    look_at_view("selected"),
    run("SelectObjects(2)"),
    look_at_view("selected"),
    run("SelectObjects(B)"),
    run("SelectObjects(A, nothing)"),
    look_at_view("selected"),
    run("SelectObjects(A, t)"),
    look_at_view("selected"),
    run("SelectObjects()"),
    look_at_view("selected"),
])

cases.write()
