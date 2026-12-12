"""Copies of movable geometry and coordinate changes made by scripts."""

from caselib import Cases, mv, setn
from scriptlib import look, run

cases = Cases("scriptobjectchanges")

cases.case("copies", [
    "A = (0, 0)", "B = (3, 0)", "n = 2", "s = Segment(A, B)", "r = Ray(A, B)",
    "g = Line(A, B)", "c = Circle(A, n)", "e = Ellipse(A, B, 3)", "f(x) = n + sin(x)",
], [
    run("s_2 = CopyFreeObject(s)"),
    run("r_2 = CopyFreeObject(r)"),
    run("g_2 = CopyFreeObject(g)"),
    run("c_2 = CopyFreeObject(c)"),
    run("e_2 = CopyFreeObject(e)"),
    run("f_2 = CopyFreeObject(f)"),
    mv("A", 0, 2),
    setn("n", 4),
])

cases.case("coordinates", ["A = (1, 2)", "P = Point(xAxis)", "Q = Point(x = 2)"], [
    run("SetCoords(A, 4, 5, \"z\")"),
    run("a = Slider(0°, 180°)"),
    run("SetCoords(a, 123, 40)"),
    look("a", "position"),
    run("SetCoords(A, Infinity, 0)"),
    run("SetCoords(A, 3, 7)"),
    run("SetCoords(P, 1/0, 0)"),
    run("SetCoords(Q, 0, 1/0)"),
    run("SetCoords(P, 2, 3)"),
])

cases.write()
