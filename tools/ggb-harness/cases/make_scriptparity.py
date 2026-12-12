"""Desktop command forms for styles, text parsing and implicit intersections."""

from caselib import Cases, setn
from scriptlib import click, look, look_at_view, run, script

cases = Cases("scriptparity")

cases.case("dynamiccolor", [
    "A = (0, 0)",
    "c = Circle(A, 2)",
    "r = 0.25",
    "a = 0.5",
    "n = 0",
], [
    script("c", "update", "SetValue(n, n + 1)"),
    run("SetDynamicColor(c, r, 0, 1)"),
    look("c", "color", "dynamic_color"),
    setn("r", 0.75),
    look("c", "color", "dynamic_color"),
    run("SetDynamicColor(c, r, 0, 1, a)"),
    look("c", "color", "alpha", "dynamic_color"),
    setn("a", 0.25),
    look("c", "color", "alpha", "dynamic_color"),
])

cases.case("filling", ["c = Circle((0, 0), 2)", "n = ?"], [
    run("SetFilling(c, 0.5)"),
    look("c", "alpha"),
    run("SetFilling(c, 2)"),
    look("c", "alpha"),
    run("SetFilling(c, n)"),
    look("c", "alpha"),
    run("SetFilling(c, 0.25)"),
    look("c", "alpha"),
])

cases.case("thickness", ["s = Segment((0, 0), (1, 1))", "c = Circle((0, 0), 2)"], [
    run("SetLineThickness(s, 300.75)"),
    look("s", "thickness", "visible"),
    run("SetLineThickness(c, 0)"),
    look("c", "thickness", "visible"),
    run("SetLineThickness(s, 0)"),
    look("s", "thickness", "visible"),
    run("SetLineThickness(s, 301)"),
    {"action": "reload"},
    look("s", "thickness", "visible"),
])

cases.case("implicit", [
    "a = 2",
    "c: x^4 + y^4 = 2",
    "d: (x - a)^4 + y^4 = 2",
    "P = Intersect(c, d)",
], [setn("a", 2.125), setn("a", 1.75)])

cases.case("parse", [
    "a = 2",
    't = "1"',
    'u = "x"',
    'v = "p + q"',
    "n = ParseToNumber(t)",
    "f = ParseToFunction(u)",
    'g = ParseToFunction(v, {"p", "q"})',
    "r = f(2)",
    "s = g(2, 1)",
    "b = 3",
], [
    run('SetValue(t, "a + 1")'),
    run('SetValue(u, "a x")'),
    run('SetValue(v, "a p + q")'),
    setn("a", 4),
    run('SetValue(t, "b + 1")'),
    run('SetValue(u, "b x")'),
    run('SetValue(v, "b p + q")'),
    setn("b", 7),
])

cases.case("copy", [
    "n = 2",
    "c = Curve(n t, t^2, t, 0, 3)",
    "A = (0, 0)",
    "B = Point(xAxis)",
], [
    run('SetColor(A, "Red")'),
    run("SetPointSize(A, 8)"),
    run("P = CopyFreeObject(A)"),
    look("P", "color", "point_size"),
    run("d = CopyFreeObject(c)"),
    run("D = d(2)"),
    run("SetCoords(B, ?, ?)"),
    run("Q = CopyFreeObject(B)"),
    run("M = CopyFreeObject((3, 4))"),
    setn("n", 4),
])

cases.case("listvalue", [
    "n = 2",
    "f(x) = n x",
    "A = (1, 2)",
    "L = {0}",
], [
    run("SetValue(L, 1, f)"),
    run("SetValue(L, 2, {A, n})"),
    setn("n", 4),
    run("SetCoords(A, 0, 0)"),
])

cases.case("value", [
    "n = 2",
    't = "value " + n',
    "g: y = n x",
    "c: x^2 + y^2 = n",
    "h: y = x + 1",
    "e: x^2 + 2y^2 = 4",
    "L = {n}",
], [
    run('SetValue(t, "replacement")'),
    run("SetValue(h, g)"),
    run("SetValue(e, c)"),
    run("SetValue(g, ?)"),
    run("SetValue(c, ?)"),
    run("SetValue(L, ?)"),
    setn("n", 4),
])

cases.case("bounds", ["n = -2"], [
    run("ZoomIn(n, -2, 6, 4)"),
    look_at_view("origin", "scale"),
    setn("n", -4),
    look_at_view("origin", "scale"),
    run("ZoomIn(2)"),
    look_at_view("origin", "scale"),
    {"action": "reload_ggb"},
    setn("n", -6),
    look_at_view("origin", "scale"),
])

cases.case("zoomundo", ["A = (0, 0)"], [
    script("A", "click", "ZoomIn(2)\nZoomOut(4)"),
    click("A"),
    look_at_view("origin", "scale"),
    {"action": "undo"},
    look_at_view("origin", "scale"),
    {"action": "redo"},
    look_at_view("origin", "scale"),
])

cases.case("attach", [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (0, 2)",
    "r = Ray(A, B)",
    "a = CircularArc(A, B, C)",
    "s = CircularSector(A, B, C)",
    "g = Line(B, C)",
    "k = Circle(A, B)",
    "L = {g, k}",
    "p = PenStroke((0, 0), (1, 0), (2, 1))",
], [
    run("r_2 = AttachCopyToView(r, 1)"),
    run("a_2 = AttachCopyToView(a, 1)"),
    run("s_2 = AttachCopyToView(s, 1, (0, 0), (8, 6), (0, 600), (800, 0))"),
    run("M = AttachCopyToView(L, 1)"),
    run("p_2 = AttachCopyToView(p, 1)"),
    run("ZoomIn(2)"),
])

cases.write()
