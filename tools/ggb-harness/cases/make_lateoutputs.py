"""Output slots through construction edits and archive reloads."""

from caselib import Cases, mv, setn

cases = Cases("lateoutputs")


def run(line):
    return {"action": "run", "line": line}


undo = {"action": "undo"}
reload = {"action": "reload_ggb"}

cases.case("tangent", ["A = (0, 0)", "P = (1, 0)", "c = Circle(A, 1)", "t = Tangent(P, c)"], [
    run("u = 1"), mv("P", 2, 0), mv("P", 0, 0), undo, reload, mv("P", 1, 0),
])
cases.case("bisectors", ["A = (0, 0)", "B = (1, 0)", "C = (0, 2)", "D = (1, 2)", "g = Line(A, B)", "h = Line(C, D)", "t = AngularBisector(g, h)"], [
    run("u = 1"), mv("D", 1, 3), undo, reload,
    mv("D", 1, 3),
])
cases.case("conic", ["k = -1", "c: x^2 + k y^2 = 4", "V = Vertex(c)",
                     "f = Focus(c)", "d = Directrix(c)"], [
    run("u = 1"), setn("k", 1), setn("k", -1), undo, reload,
])
cases.case("sides", ["A = (0, 0)", "B = (2, 0)", "n = -1", "C = (0, sqrt(n))",
                     "p = Polygon(A, B, C)"], [
    run("b = 7"), setn("n", 4), setn("n", -1), undo, reload,
])
cases.case("interval", ["f(x) = sin(x)", "h(x) = 0", "b = 10",
                        "R = Intersect(f, h, 1, b)", "d = x(R_{3})"], [
    setn("b", 2), run("R = (6, 8)"), setn("b", 10), undo, reload,
])
cases.cases[-1]["track_root_growth"] = True
cases.case("nested", ["n = -1", "region: x >= 0 && y >= 0 && x + y <= n",
                      "L = Unique({Vertex(region)})", "M = Unique({Corner(region)})"], [
    setn("n", 3), setn("n", -1), undo, reload,
])
cases.case("replacement", ["A = (0, 0)", "B = (3, 0)", "C = (0, 2)",
                           "p = Polygon(A, B, C)", "n = Area(p)", "m = Length(a)", "D = (4, 2)"], [
    run("p = Polygon(A, B, D)"), mv("D", 4, 3), undo, reload,
])
cases.case("regular", ["A = (0, 0)", "B = (2, 0)", "n = 3", "p = Polygon(A, B, n)"], [
    run("u = 1"), reload, setn("n", 5), setn("n", 3), undo, reload, setn("n", 6),
])
for case in cases.cases:
    case["track_live_labels"] = True
cases.write()
