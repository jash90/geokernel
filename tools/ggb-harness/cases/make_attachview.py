"""GGBScript: `AttachCopyToView`, a copy that keeps its place on the screen.

The window of the first view is 800 x 600 pixels large; `ZoomIn` and `Pan`
move it, and the copies follow.
"""

from caselib import Cases, setn
from scriptlib import click, look, run, script

UNDO = {"action": "undo"}
REDO = {"action": "redo"}
RELOAD = {"action": "reload"}

cases = Cases("attachview")


def attach(label, args):
    return run(f"{label} = AttachCopyToView({args})")


# == every kind of object, moved by the window
cases.case("window", [
    "A = (1, 2)",
    "B = (4, 1)",
    "v = Vector(A, B)",
    "g = Line(A, B)",
    "c = Circle(A, 2)",
    "k: x^2 + 4y^2 - 2x y = 8",
    "q = Polygon(A, B, (3, 5))",
    "p = PolyLine(A, B, (3, 5))",
], [
    attach("A_{1}", "A, 1"),
    attach("v_{1}", "v, 1"),
    attach("g_{1}", "g, 1"),
    attach("c_{1}", "c, 1"),
    attach("k_{1}", "k, 1"),
    attach("q_{1}", "q, 1"),
    attach("p_{1}", "p, 1"),
    run("ZoomIn(2)"),
    run("Pan(100, 50)"),
    run("ZoomIn(-2, -1, 6, 3)"),
    run("SetCoords(A, 2, 1)"),
    RELOAD,
    run("ZoomOut(2)"),
    UNDO,
])

cases.case("functions", [
    "n = 2",
    "f(x) = n x^2 - 1",
    "h(x) = If(x > 0, sin(x), x)",
    "l = Function(x^2, -1, 2)",
    "s = Curve(cos(t), 2sin(t), t, 0, pi)",
], [
    attach("f_{1}", "f, 1"),
    attach("h_{1}", "h, 1"),
    attach("l_{1}", "l, 1"),
    attach("s_{1}", "s, 1"),
    run("a = f_{1}(1)"),
    run("b = h_{1}(1)"),
    run("d = l_{1}(1)"),
    run("ZoomIn(2)"),
    setn("n", 3),
    run("Pan(10, 20)"),
    RELOAD,
    run("ZoomOut(2)"),
])

cases.case("lists", [
    "A = (1, 2)",
    "L = {A, (3, 1)}",
    "v = Vector(A, (3, 1))",
    "M = {v, A}",
    "N = {}",
], [
    attach("L_{1}", "L, 1"),
    attach("M_{1}", "M, 1"),
    attach("N_{1}", "N, 1"),
    run("ZoomIn(2)"),
    run("SetCoords(A, 2, 1)"),
])

# == a segment keeps its ends
cases.case("segment", [
    "A = (1, 2)",
    "B = (4, 1)",
    "s = Segment(A, B)",
], [
    attach("s_{1}", "s, 1"),
    run("ZoomIn(2)"),
    run("Pan(10, 20)"),
])

# == the four points
cases.case("corners", [
    "A = (1, 2)",
    "C = (0, 0)",
    "D = (8, 6)",
    "S = (0, 600)",
    "T = (800, 0)",
    "w = 1",
    "k = Circle(A, 1)",
], [
    attach("A_{1}", "A, w, C, D, S, T"),
    attach("A_{2}", "A, 1, (0, 0), (4, 3), (100, 500), (500, 200)"),
    attach("k_{1}", "k, 1, C, D, S, T"),
    run("SetCoords(D, 4, 6)"),
    run("SetCoords(S, 400, 600)"),
    run("ZoomIn(2)"),
    run("SetCoords(D, 0, 6)"),
    run("SetCoords(D, 8, 6)"),
    setn("w", 0),
    setn("w", 3),
    setn("w", -0.5),
    setn("w", 1.9),
    RELOAD,
    run("Pan(10, 20)"),
])

# == the number of the view
cases.case("view", [
    "A = (1, 2)",
    "t = \"text\"",
    "b = true",
    "n = 3",
], [
    attach("B", "A, 0"),
    attach("C", "A, 3"),
    attach("D", "A, -1"),
    attach("E", "A, 1.5"),
    attach("F", "A, ?"),
    attach("H", "A, 2, (0, 0), (8, 6), (0, 600), (800, 0)"),
    attach("I", "A, t"),
    attach("J", "A, b"),
    attach("K", "t, 1"),
    attach("L", "n, 1"),
    attach("M", "b, 1"),
    attach("N", "A"),
    attach("O", "A, 1, 2"),
    attach("P", "A, 1, 2, A, A, A"),
    attach("Q", "A, 1, A, 2, A, A"),
    attach("R", "A, 1, A, A, t, A"),
    attach("U", "A, 1, A, A, A, b"),
    attach("V", "(3, 4), 1"),
    run("AttachCopyToView(A, 1)"),
    run("ZoomIn(2)"),
])

# == undo and what depends on a copy
cases.case("undo", [
    "A = (1, 2)",
    "c = Circle(A, 2)",
], [
    script("A", "click", "c_{1} = AttachCopyToView(c, 1)"),
    click("A"),
    run("r = Radius(c_{1})"),
    run("ZoomIn(2)"),
    UNDO,
    REDO,
    run("Delete(c)"),
    UNDO,
    look("c_{1}", "visible"),
])

cases.write()
