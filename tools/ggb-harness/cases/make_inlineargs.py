#!/usr/bin/env python3
"""Record inline arguments of existing geometry commands."""

from caselib import Cases, mv, setn

cases = Cases("inlineargs")
cases.topic("equations")
for line in (
    "P = Intersect(x = 4, y = 4, 1)",
    "P = Intersect(y = 5, x = 5, 2)",
    "P = Intersect(100 x = -300, 100 y = 200)",
    "n = Area(x^2 + y^2 = 1)",
    "n = Circumference(x^2 + y^2 = 1)",
    "P = Center(x^2 + y^2 = 1)",
    "n = Radius(x^2 + y^2 = 1)",
    "n = Slope(x + y = 17)",
    "u = Direction(-2 x + 3 y + 1 = 0)",
    "b = AreParallel(x + y = 17, x = 4)",
    "b = ArePerpendicular(x + y = 17, x = 4)",
    "b = AreConcurrent(x + y = 17, x = 4, x = 0)",
    "b = IsTangent(x + y = 17, x^2 + y^2 = 1)",
    "u = PerpendicularVector(3 x = 4 y)",
    "u = UnitPerpendicularVector(3 x = 4 y)",
    "u = UnitVector(3 x = 4 y)",
    "P = Point(x^2 + y^2 = 1, 0.25)",
    "n = PathParameter(Point(x^2 + y^2 = 1))",
):
    cases.case("equations", [line], [])

cases.case("equations", ["a = 1", "P = Intersect(a x = 4, y = 4)"],
           [setn("a", 0), setn("a", -2), setn("a", 1)])
cases.case("equations", ["a = 1", "n = Area(x^2 + y^2 = a)"],
           [setn("a", 0), setn("a", -1), setn("a", 4)])
cases.case("equations", ["a = 1", "n = Slope(x + a y = 17)"],
           [setn("a", 0), setn("a", -2), setn("a", 1)])

cases.topic("points")
cases.case("points", ["c = Circle((1, 1), 42)"], [])
cases.case("points", ["p = Polygon((1, 1), (2, 1 / 2), 4)"], [])
cases.case("points", ["P = Centroid(Polygon((1, 1), (2, 1 / 2), (3, 1 / 3)))"], [])
cases.case("points", ["k = Curvature((1, 1), Curve(sin(t), cos(t), t, 0, 3))"], [])
cases.case("points", ["u = CurvatureVector((1, 1), Curve(sin(t), cos(t), t, 0, 3))"], [])

cases.case("equations", ["s = Arc(x^2 + y^2 = 1, (1, 1), (2, 1 / 2))"], [])
cases.case("equations", ["s = Sector(x^2 + y^2 = 1, (1, 1), (2, 1 / 2))"], [])

cases.topic("arithmetic")
cases.case("arithmetic", ["aa_{1} = 1", "b = aa_1 + aa_{1}"], [setn("aa_{1}", -2)])
cases.case("arithmetic", ["a = 1", "b = 2", "c = ab + a"], [setn("b", -2), setn("a", 0)])
cases.case("arithmetic", ["a = 1", "f = axx + a", "b = f(2)"], [setn("a", 0), setn("a", -3)])

cases.case("points", ["l = PolyLine((1, 1), (3, 1 / 3), (5, 1 / 5))"], [])
cases.case("equations", ["A = (-3, 2)", "B = (-3, -2)", "C = (3, -2)",
                         "t1 = Polygon(A, B, C)", "s = IntersectPath(t1, -3 x + 2 y = 10)"], [])
cases.case("arithmetic", ["a = log_{2}2 / (2)"], [])
cases.case("arithmetic", ["a = 2", "b = log_{2}(a)"], [setn("a", -2), setn("a", 8)])

# `Command.evaluate`: a nested command gives its first result.
reload_ggb, undo, redo = {"action": "reload_ggb"}, {"action": "undo"}, {"action": "redo"}
FIRST_RESULT = {
    "A": "A = (1, 2)", "B": "B = (4, 1)", "P": "P = (0, 5)", "C": "C = (2, 5)",
    "f": "f(x) = x^3 - 3x + 1", "g": "g = Line(A, B)", "r": "r = Line(A, P)",
    "k": "k = Ellipse((-2, 0), (2, 0), B)", "h": "h = Hyperbola((-3, 0), (3, 0), A)",
    "c": "c = Circle((0, 0), 2)", "p": "p = Parabola(A, y = -2)", "q1": "q1 = Polygon(A, B, C)",
}
cases.topic("firstresult")
for names, line in (
    ("ABk", "w = Circle(Focus(k), 2)"),
    ("ABk", "w = Segment(A, Vertex(k))"),
    ("ABk", "w = Angle(A, B, Focus(k))"),
    ("ABk", "w = Reflect(A, Axes(k))"),
    ("ABk", "w = Polygon(Focus(k), Vertex(k), B)"),
    ("ABk", "w = Radius(Circle(Focus(k), A))"),
    ("APh", "w = PerpendicularLine(P, Asymptote(h))"),
    ("APrh", "W = Intersect(r, Asymptote(h))"),
    ("ABk", "w = PerpendicularLine(A, Directrix(k))"),
    ("APp", "w = PerpendicularLine(P, Directrix(p))"),
    ("ABPgr", "W = Reflect(B, AngleBisector(g, r))"),
    ("ABCq1", "W = Rotate(A, Angle(q1), B)"),
    ("ABCq1", "W = Midpoint(Vertex(q1), C)"),
    # the other objects of these commands get no names
    ("AB", "w = Length(Segment(A, 3))"),
    ("ABCq1", "w = Area(Translate(q1, (1, 1)))"),
    ("ABCq1", "w = Area(Dilate(q1, 2, B))"),
    ("ABC", "w = Area(Rotate(Polygon(A, B, C), 30°))"),
    ("ABf", "w = Distance(B, Root(f, 0, 3))"),
    ("ABf", "w = Distance(B, Root(f))"),
    ("Af", "W = Midpoint(A, Extremum(f))"),
    ("A", "W = Midpoint(A, Extremum(x^3 - 3x))"),
    ("Af", "W = Midpoint(A, TurningPoint(f))"),
    ("AB", "w = Distance(A, Vertex(x < 3 && y < 4 && x + y > 0))"),
):
    # `q1` is the one name of two letters
    letters = [name for name in FIRST_RESULT if name in names]
    cases.case("firstresult", [FIRST_RESULT[name] for name in letters] + [line],
               [mv("A", 3, -1), reload_ggb, mv("A", 1, 2.5)])

# Tangents of a circle: two, one or none of them, and the pair on both sides.
TANGENT = ["P = (3, 1)", "c = Circle((0, 0), 2)"]
inside, around = [mv("P", 0.5, 0), mv("P", 3, 1)], [mv("P", 2, 0), mv("P", 3, -1), mv("P", -3, 2)]
for line in (
    "w = Slope(Tangent(P, c))",
    "W = Intersect(y = x + 1, Tangent(P, c))",
    "W = Reflect((4, 3), Tangent(P, c))",
    "w = Slope(Tangent(y = 2x, c))",
    "w = Slope(Tangent(P, x^2 + 2y^2 = 4))",
):
    cases.case("firstresult", TANGENT + [line], inside + around)
    cases.case("firstresult", TANGENT + [line], around + [reload_ggb, mv("P", 1, 4)])
cases.case("firstresult", ["P = (0.5, 0)", TANGENT[1], "w = Slope(Tangent(P, c))"], [mv("P", 3, 1), reload_ggb])

# The number of results changes with the input.
for start, line in ((3, "w = Distance((1, 1), Root(x^2 + a))"), (-4, "w = Distance((1, 1), Root(x^2 + a))"),
                    (-4, "W = Midpoint((1, 1), Intersect(y = a, x^2 + y^2 = 9))")):
    cases.case("firstresult", [f"a = {start}", line], [setn("a", -1), setn("a", 0), setn("a", 5), setn("a", -4)])

for step in ({"action": "redefine", "line": "w = Distance(A, Vertex(k))"}, {"action": "redefine", "line": "w = 5"},
             {"action": "redefine", "line": "k = Ellipse((0, -2), (0, 2), B)"}):
    cases.case("firstresult", [FIRST_RESULT["A"], FIRST_RESULT["B"], FIRST_RESULT["k"], "w = Distance(A, Focus(k))"],
               [mv("B", 3, 3), step, undo, redo, undo, mv("A", 0, 3)])
for name in "kw":
    cases.case("firstresult", [FIRST_RESULT["A"], FIRST_RESULT["B"], FIRST_RESULT["k"], "w = Distance(A, Focus(k))"],
               [mv("B", 3, 3), {"action": "delete", "label": name}, mv("A", 0, 3)])

cases.topic("plus")
for line in (
    "W = Vertex(Polygon(A, B, +3), 2)",
    "W = Vertex(Polygon(A, B, n + 1), 3)",
    "w = Area(Polygon(A, B, n + 1))",
    "w = Area(Polygon(A, B, +4))",
    "w = Area(Polygon(A, B, 2n - 1))",
    "w = Area(Polygon(A, B, Distance(A, B)))",
    "w = Area(Polygon(A, B, Length(l)))",
    "w = Area(Polygon(A, B, Focus(k)))",
    "w = Area(Polygon(Focus(k), A, B))",
    "w = Area(Polygon(Midpoint(A, B), C, (0, 5)))",
    "W = Centroid(Polygon(Element(l, 1), Focus(k), (0, 5)))",
    "w = Area(Polygon(l))",
    "w = Area(Polygon({A, B, C, (0, 0)}))",
    "w = Area(Polygon(A, Intersect(k, xAxis), B))",
    "w = Circle(A, +3)",
):
    cases.case("plus", ["A = (1, 2)", "B = (4, 1)", "C = (2, 5)", "n = 3", "l = {A, B, C}", "f(x) = x^3 - 3x + 1",
                        "k = Ellipse((-2, 0), (2, 0), B)", line],
               [mv("A", 3, -1), setn("n", 5), reload_ggb, setn("n", 2), mv("A", 1, 2)])

cases.topic("members")
MEMBERS = ["A = (1, 2)", "B = (4, 1)", "C = (2, 5)", "n = 3", "l = {2, 1, 4}", "v = (1, 1)", "g(x) = x^3 - x",
           "b = Line(A, C)", "k = Ellipse((-2, 0), (2, 0), B)", "h = Hyperbola((-3, 0), (3, 0), A)",
           "p = Parabola(A, y = -2)", "c = Circle((0, 0), 2)", "s = Segment(A, C)", "q = Polygon(A, B, C)"]
AROUND = [mv("A", 3, -1), setn("n", 5), reload_ggb, mv("B", 0, 3)]
for members in (
    # several results of one kind
    "Focus(k)", "Vertex(k)", "Directrix(k)", "Axes(k)", "Asymptote(h)", "Tangent(C, c)", "Tangent(C, c), A",
    "Tangent(c, Circle((5, 5), 1))", "Angle(q)", "Vertex(q)", "A, Vertex(q)", "Root(g)", "A, Focus(k)", "1, Focus(k)",
    "Focus(k), 1", "Focus(k), Vertex(k)", "Focus(k), Focus(k)", "Tangent(C, c), Tangent(C, c)",
    # results of several kinds
    "Polygon(A, B, C)", "Polygon(A, B, C), q", "Polygon(A, B, 4)", "Translate(q, v)", "Rotate(q, 30°)",
    # one result
    "Curve(t, t^2 n, t, 0, 1)", "Focus(p)", "Vertex(p)", "Directrix(p)", "Point(s, 0.5)", "Centroid(q)",
    "Barycenter({A, B}, {1, 2})", "Hyperbola(A, B, 1), Circle(A, 1)", "Rotate(A, 30°)", "Reflect(q, b)",
    "Dilate(A, 2)", "Shear(q, b, 1)", "Stretch(q, b, 2)", "Derivative(g), g", "Derivative(g, 2)", "Integral(g)",
    "Polynomial(A, B)", "UpperSum(g, 0, 1, n)", "Curvature(A, g)", "CurvatureVector(A, g)", "Perimeter(q)",
    "Area(q), Area(q) / 2", "ConvexHull({A, B, C, (0, 0)})", "Histogram({0, 1, 2}, {1, 3})",
    "BarChart({1, 2}, {3, 4})", "BoxPlot(1, 1, {1, 2, 3, 4, 5})", "Spline({A, B, C, (0, 7)})",
    "ImplicitCurve({(0, 0), (1, 0), (0, 1), (2, 3), (3, 2)})", "Turtle()", "PathParameter(Point(c, 0.5))",
    "DynamicCoordinates(A, 1, 2)", "ToPolar(A)", "ToComplex(A)", "Vector(A, Midpoint(B, C))",
    "Midpoint(A, Midpoint(B, C))", "Text(Area(q))", "FormulaText(Line(A, B))", "Union(q, Polygon(A, B, (5, 5)))",
    "IntersectPath(b, q)", "PolyLine(A, B, C)", "Sequence(Area(Polygon(A, B, (j, 1))), j, 1, 2)",
    # undefined
    "Polygon(l)", "Root(x^2 + 1)", "Tangent((1, 0), c)", "Tangent((1, 0), c), A",
):
    cases.case("members", MEMBERS + ["L = {" + members + "}", "m = Length(L)"], AROUND)
# The number of points of `Intersect(c, b)` changes with `A`.
for line in ("L = {Intersect(c, b)}", "L = {Intersect(c, b), A}", "m = Length({Intersect(c, b)})"):
    cases.case("members", MEMBERS + [line], [setn("n", 5), reload_ggb, mv("B", 0, 3)])
for line in (
    "m = Length({Tangent(C, c)})", "m = Length({Focus(k)})", "m = Length({Tangent(C, c), A})", "m = Length({Root(g)})",
    "W = Element({Focus(k)}, 2)", "m = Slope(Element({Tangent(C, c)}, 2))", "m = Length({Vertex(k), A})",
    "m = Sum({Area(q), Area(Polygon(A, B, C))})", "m = Length({Polygon(A, B, C)})", "m = Length({Derivative(g), g})",
    "L = Join({Focus(k)}, {A})", "L = Reverse({Focus(k)})", "L = Append({Focus(k)}, A)", "L = {Focus(k)} + v",
    "L = 2 {Focus(k)}", "L = {Area(q), 2} + 1", "L = {Slope(Tangent(C, c)), 2}", "L = Zip(X + v, X, {Focus(k)})",
    "m = Mean({Area(q), Perimeter(q)})", "L = Sequence({Focus(k)}, j, 1, 2)", "m = Element({Focus(k)}, 1) == A",
    't = "a" + {Focus(k)}', "m = Length({Axes(k)})",
):
    cases.case("members", MEMBERS + [line], AROUND)
for line, step in (
    ("L = {Focus(k)}", {"action": "redefine", "line": "L = {Vertex(k)}"}),
    ("L = {Focus(k)}", {"action": "redefine", "line": "L = {1, 2}"}),
    ("L = {Derivative(g), g}", {"action": "redefine", "line": "g(x) = x^2"}),
):
    cases.case("members", MEMBERS + [line], [mv("A", 0, 4), step, undo, redo, undo, mv("A", 2, 2), reload_ggb])
for line, name in (("L = {Polygon(A, B, C)}", "C"), ("L = {Focus(k)}", "k"), ("L = {Focus(k)}", "L")):
    cases.case("members", MEMBERS + [line], [mv("A", 0, 4), {"action": "delete", "label": name}, mv("A", 2, 2)])

cases.topic("memberparts")
PARTS = MEMBERS + ["f(x) = x^3 - 3x + 1", "M = {{1, 2}, {3, 4}}"]
for line in (
    # an operator takes the first result, brackets and a plus sign all of them
    "L = {Focus(k) + 1}", "L = {Root(f) + (0, 1)}", "L = {Angle(q) / 2}", "L = {Vertex(q) + (1, 0)}",
    "L = {Focus(k) == A}", "L = {(Focus(k))}", "L = {+Focus(k)}", "L = {-Focus(k)}", "L = {(Tangent(B, c))}",
    "L = {Focus(k) + 1, Focus(k)}", "m = Length({(Focus(k)), Focus(k) + 1})",
    # results of two kinds
    "L = {Angle(A, B, 30°)}", "L = {Angle(A, B, 45°), 1}", "m = Length({Angle(A, B, 30°)})",
    # beside an equation
    "L = {Intersect(b, k), x^2 + y^2 = 3}", "L = {Focus(k), y = 2x}",
    # beside a named object
    "m = Slope(Element({Line(A, B), b}, 1))", "m = Slope(Element({Line(A, B), b}, 2))",
    "W = Intersect(Element({Line(A, B), b}, 1), xAxis)", "m = Area(Element({Polygon(A, C, (0, 0)), q}, 1))",
    "L = {Element({Line(A, B), b}, 1), 1}", "m = Slope(Element(Reverse({Line(A, B), b}), 1))",
    # each step of a list has its own results
    "L = Sequence({Distance(A, (j, 9)), j}, j, 1, 2)", "L = Sequence({Circle(A, j)}, j, 1, 3)",
    "L = Sequence({j, 2 Area(q)}, j, 1, 3)", "L = Zip({P, Distance(P, B)}, P, {A, C})",
    "L = Sequence({Integral(f, 0, j)}, j, 1, 2)", "L = Sequence({Segment(A, (j, 1)), Line(B, (j, 3))}, j, 1, 2)",
    "L = Sequence(Join({Area(Polygon(A, B, (j, 9)))}, {j}), j, 1, 2)", "L = Sequence({Angle(A, B, j°)}, j, 1, 2)",
    "m = Radius(Element(Sequence({Circle(A, j)}, j, 1, 3), 3, 1))",
    "L = Sequence(x^2 + y^2 = Distance(A, (j, 9)), j, 1, 2)",
    "m = Radius(Element(Sequence(x^2 + y^2 = Distance(A, (j, 9)), j, 1, 2), 2))",
    # integrals and values of lists
    "L = Sequence(j + Integral(f, 0, Area(q)), j, 1, 3)", "L = Zip(j + Integral(f, 0, Area(q)), j, l)",
    "m = Iteration(j + Integral(f, 0, Slope(Line(A, B))), j, {1}, 2)", "w = Circle(A, n + Integral(f, 0, 2))",
    "L = Sequence(j + Integral(Derivative(f), 0, 1), j, 1, 3)", "m = Integral(Derivative(f), 0, 1)",
    "m = Integral(Derivative(f), 0, 1) + 1", "m = Integral(f, Derivative(f), 0, 1)", "m = Integral(x Area(q), 0, 1)",
    "W = Root(f + Determinant(M), -30, 30)", "W = Root(f + Sum(j Determinant(M), j, 1, 3), -30, 30)",
    "W = Extremum(f + Length(l), -3, 0)",
):
    cases.case("memberparts", PARTS + [line], AROUND)

cases.write()
