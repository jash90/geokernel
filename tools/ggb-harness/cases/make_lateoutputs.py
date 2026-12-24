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

# Labels that appear after the command ran, and edits of them.
TANGENT = ["A = (0, 0)", "P = (1, 0)", "c = Circle(A, 1)", "t = Tangent(P, c)"]
HYPERBOLA = ["k = -1", "c: x^2 + k y^2 = 4", "V = Vertex(c)"]
TRIANGLE = ["A = (0, 0)", "B = (2, 0)", "n = -1", "C = (0, sqrt(n))", "p = Polygon(A, B, C)"]
SQUARE = ["A = (0, 0)", "B = (2, 0)", "n = -1", "m = -1", "C = (2, sqrt(n))",
          "D = (sqrt(m) - 1, 1)", "p = Polygon(A, B, C, D)"]
redo = {"action": "redo"}

cases.case("latetangent", TANGENT, [
    mv("P", 2, 0), mv("P", 3, 0), undo, run('Rename(f, "q1")'), mv("P", 1.5, 0), mv("P", 2, 0),
    undo, reload, run("Delete(q1)"), undo, reload,
])
cases.case("latetangent", TANGENT, [
    mv("P", 2, 0), mv("P", 3, 0), undo, run("g = PerpendicularLine(A, f)"), run("Delete(t)"), undo,
    run("Delete(f)"), undo, reload,
])
cases.case("latetangent", TANGENT + ["n = 1", "d = Circle((5, 5), n)"], [
    mv("P", 2, 0), mv("P", 3, 0), undo, setn("n", 2), run("Delete(n)"), mv("P", 3, 0),
    run("Delete(f)"), undo, undo, undo, undo, redo, redo, redo, redo,
])
cases.case("latevertex", HYPERBOLA, [
    setn("k", 1), run('Rename(V_{3}, "W")'), setn("k", -1), setn("k", 1), undo,
    run("X = Midpoint(V_{4}, W)"), reload, run("Delete(W)"), undo, reload,
])
cases.case("latevertex", HYPERBOLA, [
    run("V_{3} = 5"), setn("k", 1), run('Rename(V_{1}, "W")'), undo, run("Delete(V_{4})"), undo,
])
cases.case("latesides", TRIANGLE, [
    run("b = 7"), setn("n", 4), run('Rename(a, "w")'), run("m = Length(b)"), setn("n", -1),
    undo, reload, run("Delete(w)"), undo, reload,
])
cases.case("latesides", TRIANGLE + ["E = (3, 3)", "F = (4, 3)", "G = (3, 5)"], [
    run("q = Polygon(E, F, G)"), run("D = (1, 1)"), setn("n", 4), run("Delete(b)"), undo, reload,
    run("Delete(q)"), undo,
])
cases.case("latebetween", TANGENT, [
    run("q = Polygon((3, 0), (4, 0), (4, 1))"), mv("P", 2, 0), mv("P", 3, 0), undo,
    run('Rename(t, "y1")'), run("Line(A, P)"), undo, undo, redo, reload,
])
cases.case("latebetween", TANGENT, [
    run("u = 1"), reload, run("Line(A, (5, 5))"), run("q = Polygon((3, 0), (4, 0), (4, 1))"),
    run("Delete(f)"), mv("P", 2, 0), run("Line(A, (5, 6))"), undo, undo, redo, run("Delete(q)"),
    undo, run('Rename(f, "q1")'), undo, reload,
])
cases.case("latebetween", TANGENT + ["q = Polygon((3, 0), (4, 0), (4, 1))", "f_{1} = 3"], [
    mv("P", 2, 0), reload, run("Line(A, P)"), run("Delete(q)"), undo, reload,
])
cases.case("latebetween", TANGENT + ["s = Tangent(P, c)", "g = 3", "f_{1} = 3", "f = 3"], [
    mv("P", 2, 0), mv("P", 3, 0), undo, reload, run('Rename(g, "z1")'),
])
cases.case("latebetween", HYPERBOLA, [
    run("V_{3} = 5"), run("w = V_{3} + 1"), run("d: x^2 + 4 y^2 = 16"), run("V = Vertex(d)"),
    setn("k", 1), undo, setn("k", 1), run("Delete(V_{4})"), undo, reload,
])
cases.case("lateredefine", TANGENT, [
    mv("P", 2, 0), mv("P", 3, 0), undo, run("f = Line(A, (1, 5))"), undo, reload,
])
cases.case("lateredefine", TANGENT, [
    mv("P", 2, 0), mv("P", 3, 0), undo, run("g = PerpendicularLine(A, f)"),
    run("f = Line(A, (1, 5))"), undo, reload,
])
cases.case("lateredefine", HYPERBOLA, [
    run("u = 1"), setn("k", 1), run("V_{4} = (7, 7)"), undo, run("k = -2"), undo,
])
cases.case("latepartial", SQUARE, [
    run("u = 1"), setn("n", 4), run('Rename(b, "w")'), setn("m", 1), run('Rename(d, "z1")'),
    setn("m", -1), undo, undo, undo, undo, setn("m", 1), reload,
])
cases.case("latepartial", HYPERBOLA, [
    run('Rename(V_{1}, "W")'), setn("k", 1), run("Delete(W)"), undo, undo, setn("k", 1), reload,
])
cases.case("latepartial", TRIANGLE, [
    run('Rename(c, "w")'), setn("n", 4), run('Rename(a, "v")'), undo, undo, reload,
])
cases.case("latepartial", SQUARE, [
    run("u = 1"), setn("n", 4), run("c = 3"), setn("m", 1), run("Delete(d)"), undo, reload,
])
cases.case("latereload", HYPERBOLA, [
    run("u = 1"), reload, setn("k", 1), run('Rename(A, "W")'), run("Delete(B)"), undo, reload,
])
cases.case("latereload", TRIANGLE, [
    run("u = 1"), reload, setn("n", 4), run('Rename(f, "w")'), run("Delete(g)"), undo, reload,
])
cases.case("lateregular", ["A = (0, 0)", "B = (2, 0)", "n = 3", "p = Polygon(A, B, n)"], [
    setn("n", 5), run('Rename(D, "Z")'), run("M = Midpoint(Z, E)"), setn("n", 3), setn("n", 5),
    undo, reload, run("Delete(i)"), undo,
])
# The point that makes room was defined twice.
cases.case("latetwice", HYPERBOLA, [
    run("V_{3} = (5, 5)"), run("V_{3} = (6, 6)"), setn("k", 1), run("u = 1"), run("Delete(u)"),
    undo, undo, redo, run('Rename(V_{4}, "W")'), run("Delete(V_{3})"), undo, reload,
])
LOOK = ["visible", "in_view", "line_type", "label_mode", "layer"]
cases.case("latelook", TANGENT + ["k = -1", "d: x^2 + k y^2 = 4", "V = Vertex(d)"], [
    run("u = 1"), setn("k", 1), mv("P", 2, 0), mv("P", 3, 0), undo,
] + [{"action": "look", "label": label, "fields": LOOK}
     for label in ["t", "f", "V_{1}", "V_{3}"]])
cases.case("waitingaxes", ["k = 0", "c: x^2 + k y^2 = 4"], [
    run("a = Axes(c)"), setn("k", 2), undo, reload,
])
# `Focus` and `Vertex` label their first point at once, defined or not.
cases.case("waitingpoints", ["k = 0", "c: x^2 + k y^2 = 4"], [
    run("F = Focus(c)"), run("V = Vertex(c)"), setn("k", 2), undo, reload, setn("k", 2),
])
# Two circles that cross have two common tangents, circles apart have four.
CIRCLES = ["A = (0, 0)", "B = (3.5, 0)", "c = Circle(A, 3)", "d = Circle(B, 1)"]
COMMON = "t = Tangent(c, d)"
cases.case("latecommon", CIRCLES, [
    run(COMMON), mv("B", 6, 0), mv("B", 3.5, 0), undo, reload,
])
cases.case("latecommon", CIRCLES + [COMMON], [
    run("u = 1"), reload, mv("B", 6, 0), run("w = 1"), undo, reload,
])
cases.case("latecommon", CIRCLES + [COMMON], [
    mv("B", 6, 0), run("Delete(t_{3})"), undo, run("Delete(t_{1})"), undo, reload,
    run("Delete(t_{1})"), undo,
])
cases.case("latecommon", CIRCLES + [COMMON], [
    run("Delete(t_{1})"), undo, mv("B", 6, 0), reload,
])
cases.case("latecommon", CIRCLES + [COMMON], [
    run('Rename(t_{2}, "b1")'), mv("B", 6, 0), run("u = 1"), reload,
])
# The third one appears alone when the circles touch.
cases.case("latecommon", CIRCLES + [COMMON], [
    run("u = 1"), mv("B", 4, 0), mv("B", 6, 0), reload,
])
cases.case("latecommon", CIRCLES + [COMMON], [
    mv("B", 4, 0), run('Rename(t_{3}, "v1")'), mv("B", 6, 0), reload,
])
# A rename of the outer ones leaves the names that the inner ones wait for.
for renames in (
    ['Rename(t_{2}, "t")'], ['Rename(t_{2}, "s")', 'Rename(s, "t_{2}")'], ['Rename(t_{1}, "v")'],
    ['Rename(t_{2}, "t_{3}")'],
):
    cases.case("latecommon", CIRCLES + [COMMON], [*map(run, renames), mv("B", 6, 0), reload])
BOTH = [run('Rename(t_{1}, "a1")'), run('Rename(t_{2}, "b1")')]
cases.case("latecommon", CIRCLES + [COMMON], [
    *BOTH, mv("B", 6, 0), undo, mv("B", 6, 0), reload,
])
cases.case("latecommon", CIRCLES + [COMMON], [*BOTH, mv("B", 6, 0), run("u = 1"), reload])
# A number of the user has one of the names.
cases.case("latecommon", CIRCLES + [COMMON], [
    run("t_{3} = 7"), run("v = t_{3} + 1"), mv("B", 6, 0), reload,
])
# A new definition of a circle defines the inner ones.
cases.case("latecommon", CIRCLES + [COMMON], [
    run("q = Slope(t_{1})"), run("c = Circle(A, 2)"), undo, redo, reload,
])
# Without a name for the command every output gets a default one.
cases.case("latebare", ["A = (0, 0)", "P = (2, 0)", "c = Circle(A, 1)"], [
    run("Tangent(P, c)"), mv("P", 0, 0), undo, reload,
])
cases.case("latebare", CIRCLES, [
    run("Tangent(c, d)"), mv("B", 6, 0), undo, mv("B", 6, 0), reload,
])
cases.case("latebare", CIRCLES, [
    run("Tangent(c, d)"), mv("B", 6, 0), run("u = 1"), undo, reload,
])
cases.case("latebare", ["k = -1", "h: x^2 + k y^2 = 4"], [
    run("Vertex(h)"), setn("k", 1), undo, reload, setn("k", 2),
])
CONIC = ["k = 2", "e: x^2 + k y^2 = 4"]
for command in ["Focus(e)", "Vertex(e)", "Directrix(e)", "Axes(e)"]:
    cases.case("latebare", CONIC, [
        run(command), setn("k", -1 if command == "Vertex(e)" else 1), undo, reload,
    ])
cases.case("latebare", ["k = -1", "h: x^2 + k y^2 = 4"], [
    run("Asymptote(h)"), setn("k", 1), undo, reload,
])
cases.case("latebare", ["A = (0, 0)", "B = (1, 0)", "C = (0, 2)", "D = (1, 3)", "g = Line(A, B)",
                        "h = Line(C, D)"], [
    run("AngularBisector(g, h)"), mv("D", 1, 2), undo, reload,
])
cases.case("latebare", ["A = (0, 0)", "B = (2, 0)", "c = Circle(A, 1)", "g = Line(A, B)"], [
    run("Tangent(g, c)"), mv("B", 0, 0), undo, reload,
])
cases.case("latebare", ["A = (0, 0)", "P = (2, 0)", "c = Circle(A, 1)", "f = 3", "g_{1} = 4"], [
    run("Tangent(P, c)"), run("Tangent(P, c)"), run("Vertex(c)"), reload,
])
for case in cases.cases:
    case["track_live_labels"] = True
cases.write()
