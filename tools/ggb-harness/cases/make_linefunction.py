#!/usr/bin/env python3
"""Writes cases/linefunction.json: a function as the direction of a line.

`Line(A, f)` and `PerpendicularLine(A, f)` take a function (`Lineable2D`):
its slope when it is a polynomial of degree one, else no direction, so the
line is undefined. The steps move the point and drive the slope through 0.
"""

from caselib import Cases, live_case, mv, num, pt, setn

cases = Cases("linefunction")
case = cases.case
topic = cases.topic

topic("linear")
for a, b in [(2, 1), (-0.5, 3), (1, 0)]:
    case(
        "linear",
        [pt("A", 1, 2), num("a", a), num("b", b), "f(x) = a x + b",
         "g = Line(A, f)", "h = PerpendicularLine(A, f)"],
        [mv("A", -3, 0.5), setn("a", 0), setn("a", -3), setn("b", 2)],
    )
case(
    "linear",
    [pt("A", 2, -1), "f(x) = 3 (x - 1) + x", "g = Line(A, f)", "h = PerpendicularLine(A, f)"],
    [mv("A", 0, 0)],
)

topic("other")
for definition in ["f(x) = x^2", "f(x) = 3", "f(x) = sin(x)", "f(x) = x^2 - x^2 + 2x"]:
    case(
        "other",
        [pt("A", 1, 2), definition, "g = Line(A, f)", "h = PerpendicularLine(A, f)"],
        [mv("A", 4, -1)],
    )

# == calls: any object with a function form is called like a function
# (`FunctionParser.makeFunctionNode`, `Evaluatable`)

topic("calls")
CALLS = {
    "A": "A = (1, 2)",
    "B": "B = (4, 3)",
    "l": "l = Line(A, B)",
    "r": "r = Ray(A, B)",
    "s": "s = Segment(A, B)",
    "v": "v = Vector(A, B)",
    "p": "p = Polygon(A, B, (0, 6))",
    "q": "q = PolyLine(A, B, (0, 6))",
    "k": "k = Circle(A, B)",
    "d": "d = CircularArc(A, B, (0, 6))",
    "c": "c: y = x^2 - x(B)",
    "h": "h: x y = x(B)",
    "g": "g: x^2 + 2y = x(B)",
    "w": "w: y^2 = x + x(B)",
    "n": "n: x^2 + 3x = x(B)",
    "e": "e: x^2 + y^2 = x(B)",
}


def calls(lines, edits=None):
    """The line after the objects it names, then edits, undo, redo, a file."""
    live_case(cases, "calls", CALLS, lines, edits or [
        mv("B", 1, 5), mv("B", 5, 1), {"action": "undo"}, {"action": "redo"},
        {"action": "reload_ggb"}, mv("B", 3, -2),
    ])


for name in "lrscvpqkdhgwne":
    calls([f"u = {name}(2)"])
for line in (
    "u = s (2)", "u = 2s", "u = s(A)", "u = l(A)", "u = c(A)", "u = r(-3)", "u = s(2) + 1", "u = 2 s(2)",
    "u = s(2, 3)", "u = c(2) c(3)", "u = s(x(A))", "u = xAxis(2)", "u = yAxis(2)", "u = s(2)^2",
    "U = (2, s(2))", "U = (2, c(2))", "L = {s(1), s(2)}", 'T = "a" + s(2)', "u: y = s(x)",
    "f(x) = s(x)", "f(x) = r(x) + 1", "f(x) = s(x) + 1", "f(x) = c(x)", "f(x) = k(x)", "f(x) = d(x)", "f(x) = x + k(2)", "f(x) = x s(2)",
    "f(x) = 2 c(x) + s(x)", "f(t) = s(t)", "f(x) = xAxis(x) + x", "f(x) = If(x < 1, s(x), c(x))",
    "u = Integral(s(x), 0, 2)", "u = Integral(c(x), 0, 2)", "f = Derivative(s(x))", "f = Derivative(c(x))",
    "L = Sequence(s(i), i, 1, 3)", "L = Sequence(c(i), i, 1, 3)", "L = Sequence(l(i), i, 1, 3)", "L = {s(x), l(x)}", "L = Sequence(i s(x), i, 1, 2)",
    "u = Sum(s(i), i, 1, 3)",
):
    calls([line])
# Readers of a function that calls a line or a conic.
for body in ("l(x) + 1", "s(x) + 1", "c(x) - 1", "r(x) x", "g(x)"):
    calls([f"f(x) = {body}", "f1(x) = f'(x)"])
    calls([f"f(x) = {body}", "t = Tangent(1, f)"])
    calls([f"f(x) = {body}", "u = Integral(f, 0, 2)"])
    calls([f"f(x) = {body}", "R = Root(f)"])
calls(["f(x) = s(x) + 1", "R = Root(f)"], [mv("B", 5, 6), mv("B", 1, 5), mv("B", 2, 9)])
calls(["f(x) = c(x)", "E = Extremum(f)"])
# In an equation.
for line in ("u: y = l(x)", "u: y = r(x) + 1", "u: y = c(x)", "u: y = 2 s(x) + 1", "u: y = s(2) x",
             "u: y = l(2) x", "u: y = c(2) x", "u: y = k(2) x", "u: x^2 + y^2 = s(2)", "u: y = s(2 x)", "u: y = l(2 x)",
             "u: y = l(x)^2", "u: y = s(x)^2", "u: y = s(y)", "u: y = l(x^2)", "u: y = d(2) x", "u: y = d(x)",
             "u: y = e(2) x", "u: y = Max(l(2), 3) x", "u: y = Max(s(2), 3) x",
             "u: y = Sum(l(j), j, 1, 3) x", "u: y = Sum(s(j), j, 1, 3) x", "u: y = sin(l(2)) x", "u: y = abs(s(2)) x",
             "u: x^2 + y^2 = Max(c(2), 5)"):
    calls([line])
calls(["u: y = xAxis(2) x"], [{"action": "reload_ggb"}])
# An undo reads the saved line back as a function, so this one only moves.
calls(["u: s(x) = y"], [mv("B", 1, 5), mv("B", 5, 1)])
# The source is deleted, redefined, undefined.
for line in ("u = s(2)", "f(x) = s(x) + 1", "u = c(2)", "f(x) = c(x)"):
    source = "s" if "s(" in line else "c"
    calls([line], [{"action": "delete", "label": source}, {"action": "undo"}, {"action": "redo"},
                   {"action": "undo"}, mv("B", 2, 2)])
calls(["u = s(2)"], [{"action": "redefine", "line": "s = Segment(B, (0, 0))"}, mv("B", 2, 2), {"action": "undo"},
                     {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])

cases.write()
