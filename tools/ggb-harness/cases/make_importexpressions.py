"""Saved expression operations also accepted by the algebra input."""

from caselib import Cases, mv, setn

cases = Cases("importexpressions")

cases.case("matrix", [
    "n = 2",
    "m = {{1, 3}, {0, 1}}",
    "p = {{2, 1}} * m^n",
    "q = m^(-1)",
    "r = m^0",
    "s = m * {{1}, {2}, {3}}",
], [setn("n", 3)])

cases.case("constantintersection", [
    "f(x) = x^2",
    "h = 9",
    "A = Intersect(f, h, 1)",
    "B = Intersect(f, h, 2)",
    "L = {Intersect(f, 4)}",
], [setn("h", 16)])

# A polygon, a polyline, an arc, a sector and a segment are numbers: the
# area or the length.
shapes = "shapenumbers"
polygon = ["A = (0, 0)", "B = (3, 0)", "C = (0, 3)", "p = Polygon(A, B, C)"]
undone = [mv("B", 5, 0), {"action": "undo"}, {"action": "redo"}]
saved = [mv("B", 5, 0), {"action": "reload_ggb"}, mv("B", 1, 0), mv("B", 0, 0)]
operators = ["n = p / 2", "m = n + 1", "k = 2p", "q = p + 1", "r = sqrt(p)", "u = -p", "v = p^2", "w = abs(p)",
             "d = p - p", "e = p * 1°", "g = sin(p)", "h = 1 / p"]
cases.case(shapes, polygon + operators, saved)
cases.case(shapes, polygon + operators, undone)
cases.case(shapes, polygon + ["n = If(p > 4, 1, 2)", "o = p > 4", "j = p == 4.5", "d = p != 4.5", "e = p > 4 && p < 9",
                              "l = {p / 2, p + 1}", "s = Sum(l)", "t = p <= 4.5"], saved)
cases.case(shapes, polygon + ["D = (p, 1)", "E = (p; 30°)", "F = (1; p)", "G = A + (p, 0)", "H = p (1, 2)",
                              "u = p (1, 1) - (0, p)"], saved)
cases.case(shapes, polygon + ["f(x) = p x", "n = f(2)", "g(x) = x^2", "m = g(p)", "k = f(p)", "h(x) = p + x^2",
                              "q = h(1)", "r = Integral(h, 0, 1)", "P = Intersect(f, h, 1)", "t = g(p / 2)",
                              "v = Tangent(1, f)", "w(x) = f'(x)", "j = w(2)", "i(x) = If(x > p, x, p)", "o(x) = p", "l = o(1)"], saved)
cases.case(shapes, ["A = (0, 0)", "B = (3, 0)", "s = Segment(A, B)", "n = (s, 1)", "m = (s; 30°)", "k = A + (s, 0)",
                    "f(x) = x^2", "q = f(s)", "r = s / 2", "u = (1, s)", "v = -s", "h(x) = s x", "w = h(s)"], saved)
cases.case(shapes, ["A = (0, 0)", "B = (3, 0)", "C = (0, 3)", "a = CircularArc(A, B, C)", "s = CircularSector(A, B, C)",
                    "w = PolyLine(A, B, C)", "n = a / 2", "m = s / 2", "k = w / 2", "D = (a, s)", "E = (w; 1)",
                    "f(x) = a x", "g(x) = x + s", "h(x) = x w", "q = f(w)", "r = sqrt(s) + a^2 - w", "b = a < w", "u = If(s > 7, a / 1, w / 1)"], saved)
cases.case(shapes, polygon + ["i: x + p y = 1", "g: y = p x + 1", "h: p x + y = 2", "o: x^2 + y^2 = p"], saved)
cases.case(shapes, polygon + ['s = "area " + (p + 1)', 't = "" + p', 'u = "a" + p / 2'], saved)
cases.case(shapes, polygon + ["n = Mod(p, 2)", "m = Max(p, 1)", "k = floor(p)", "r = round(p, 1)", "q = p!",
                              "u = random() 0 + p", "v = atan2(p, 1)"], saved)
cases.case(shapes, ["A = (0, 0)", "B = (1, 0)", "C = (1, 1)", "D = (0, 1)", "p = Polygon(A, B, C, D)", "n = p / 0",
                    "m = 1 / (p - 1)"], [mv("B", 5, 0), mv("C", 0, 1)])

# An arc in a function: only a function of one variable that reads the arc itself is undefined.
read = "arcfunctions"
arcs = ["r = CircularArc((0, 0), (1, 0), (0, 1))", "v = CircularSector((0, 0), (1, 0), (0, 1))", "D = (1, 0)"]
reload = [{"action": "reload_ggb"}]
cases.case(read, arcs + ["g(x, y) = x + y (r != v)", "n = g(1, 2)", "h(x, y) = r x + y", "m = h(1, 2)",
                         "i(x, y) = x + y > 1 && r != v", "q(x, y) = If(D ∈ r, x, 2) + y", "s = q(3, 1)"], reload)
cases.case(read, arcs + ["c = Curve(t (r != v), t, t, 0, 1)", "P = c(0.5)"], reload)
cases.case(read, arcs + ["c = Curve(r cos(t), t, t, 0, 1)", "P = c(0)"], reload)
cases.case(read, arcs + ["f(x) = x IsDefined(r)", "n = f(2)", "h(x) = x > 1 && IsDefined(r)", "i(x) = If(IsDefined(r), x, 2)", "k = i(3)",
                         "o(x) = If(D ∈ r, x, 2)", "p = o(3)", "s(x) = x Radius(r)", "t = s(2)"], reload)
cases.case(read, arcs + ["f(x) = x (D ∈ r)", "n = f(2)", "g(x) = r + x", "m = g(3)"], reload)

# A formula, a text or a sequence takes the results of commands that need objects.
nested = "nestedcommands"
plane = ["A = (1, 2)", "B = (4, 1)", "C = (2, 5)", "n = 3", "f(x) = x^3 - 3x + 1", "g = Line(A, B)", "h = Line(A, C)",
         "e = Ellipse((-2, 0), (2, 0), B)", "c = Circle((0, 0), 2)", "q = Polygon(A, B, C)", "l = {A, B, C}", "v = (1, 2)",
         "s = Segment(A, C)", "m = {1, 2, 5}"]
steps = [mv("A", 3, -1), setn("n", 5), {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}, mv("B", 0, 0)]


def group(lines, before=(), after=()):
    for first in range(0, len(lines), 9):
        some = [f"w_{{{k + 1}}} = {line}" for k, line in enumerate(lines[first:first + 9])]
        cases.case(nested, plane + list(before) + some, steps + list(after))


group([
    "Area(Polygon(A, B, C)) / 2", "2 Slope(Line(A, B)) + 1", "Distance(Midpoint(A, B), C) + 1", "Radius(Circle(A, B)) + 1",
    "Area(q) / 2", "Perimeter(q) + 1", "sqrt(Area(q))", "Area(q) > 2", "If(Area(q) > 2, 1, 0)",
    "UpperSum(f, 0, 1, n) - LowerSum(f, 0, 1, n)", "TrapezoidalSum(f, 0, 1, n) 2", "Curvature(A, f) + 1", "x(Centroid(q))",
    "y(Focus(e)) + 1", "x(Vertex(e)) + 1", "Angle(q) + 1", "Angle(q) + 1°", "Distance((5, 5), g) + 1",
    "Angle(v, (1, 0)) + 1", "Slope(Tangent(A, c)) + 1", "Slope(Tangent(C, c)) + Slope(Tangent(B, c))",
    "Circle(A, Area(q) / 2)", "Circle(A, 1 + Area(Polygon(A, B, C)) / 2)", "Circle(A, 1 + Area(q))",
    "Distance(A, Centroid(q) + v)", "2 (Area(Polygon(A, B, C)) + Slope(Line(A, B)))", "Max(Area(q), 2) + 1",
    "Area(q)^2", "-Area(q)", "abs(Slope(Line(A, B)))", "sin(Angle(Line(A, B), Line(A, C)))", "Area(q) == 5",
    "Distance(A, Midpoint(B, C)) > 2 && true", "Radius(Incircle(A, B, C)) / Radius(Circle(A, B, C))",
    "Integral(f, 0, 1) + Area(q)", "Sum({Area(q), 2}) + 1", "Element(m, 2) Area(q)", "floor(Area(Polygon(A, B, C)) / 2)",
    "Area(Polygon(A, B, C)) / 0", "Segment(A, B) / 2", "CircularArc(A, B, C) + 1", "Length(l) + Area(q)",
    "Radius(c) + Area(q)", "f(Area(q))", "f(Area(Polygon(A, B, C)) / 5)", "AffineRatio(A, B, Midpoint(A, B)) + 1", "Area(q)°",
    "Area(q)!", "Mod(Area(q), 2)", "Radius(x^2 + y^2 = Distance(A, Midpoint(B, C)))", "Area(x^2 + y^2 = Area(q))",
])
group([
    "Centroid(Polygon(A, B, C)) + (0, 1)", "Centroid(q) + v", "Root(f, 1) + v", "Root(f) + v", "Focus(e) + v", "Focus(e) / 2",
    "(Midpoint(A, B) + Center(Circle(A, B, C))) / 2", "(Area(q), 1)", "(Area(Polygon(A, B, C)); 30°)",
    "(Slope(Line(A, B)), Area(q) / 2)", "(Length(f, +3, 5), 1)", "Vector(A, B) + Vector(A, Midpoint(B, C))",
    "2 UnitVector(Line(A, B))", "Intersect(Line(A, B), Line(B, C)) + v", "Reflect(A, Line(B, C)) + v",
    "Rotate(A, 30°, Midpoint(B, C)) + v", "Point(g, 0.25) + v", "Extremum(f) - v", "ClosestPoint(Line(B, C), A) + v",
    "Translate(A, Vector(B, C)) + v", "(x(Focus(e)), y(Centroid(q)))", "TriangleCenter(A, B, C, n) + v",
    "Element(l, 2) + Centroid(q)", "Direction(Line(A, B)) + v",
])
group([
    '"d " + Line(A, B)', '"area " + Area(q)', '"c " + Circle(A, B)', '"f\' = " + Derivative(f)', '"p " + Polygon(A, B, C)',
    '"x " + Focus(e)', '"x " + Tangent(C, c)', '"x " + Area(Polygon(A, B, C)) / 2', '"x " + (Area(q) + 1)',
    'Line(A, B) + " d"', '"a" + Line(A, B) + "b" + Circle(A, B)', '"m " + Midpoint(A, Midpoint(B, C))',
    '"e " + Ellipse(A, B, C)', '"i " + Integral(f)', '"a " + Angle(q)', '"g " + g + Line(B, C)', '"t" + Text(Area(q))',
    '"r " + Ray(A, B)', '"f " + Function(x^2, 0, 1)', 'If(Area(q) > 2, "big", "small")', '"k " + Curve(t, t^2, t, 0, 1)',
])
# A local variable is not the slider `k`.
local = [
    "Sequence(Area(Polygon(A, B, (k, 1))) / 2, k, 1, 3)", "Sequence(Centroid(Polygon(A, B, (k, 1))) + v, k, 1, 3)",
    "Sequence(k + Area(q), k, 1, 3)", "Sequence(k Area(Polygon(A, B, C)), k, 1, 3)",
    "Sum(Sequence(Area(Polygon(A, B, (k, 7))) / 2, k, 1, 3)) + 1", "Zip(Area(Polygon(A, B, k)) / 2, k, {C, (7, 7)})",
    "Zip(Distance(k, Midpoint(A, B)) + 1, k, l)", "Element(Sequence(Area(Polygon(A, B, (k, 7))) / 2, k, 1, 3), 2) + 1",
    "Iteration(Area(Polygon(A, B, (k, 7))) / 2, k, {1}, 2)", "IterationList(Distance((k, 1), Midpoint(A, B)) / 2, k, {1}, 3)",
    "Iteration(Area(Polygon(A, B, (k, 7))), k, {1}, 2)", "Sum(Area(q) k, k, 1, 3)",
    "Sequence(If(Area(Polygon(A, B, (k, 7))) > 3, 1, 0), k, 1, 3)", "Curve(k Area(q), k, k, 0, 1)",
]
group(local)
group(local + ["k + Sum(Sequence(Area(Polygon(A, B, (k, 7))) / 2, k, 1, 3))"], ["k = 7"], [setn("k", 2)])
inside = "a command inside a command is not supported"
kinds = "not a number, a point, a boolean or a segment"
cases.case(nested, plane, [{"action": "reject", "line": "w = " + line, "error": error} for line, error in (
    ("Line(A, B) + 1", f"`Line(A, B)` is a line, {kinds}"),
    ("Circle(A, B) + 1", f"`Circle(A, B)` is a circle, {kinds}"),
    ("LeftSum(f, 0, 1, n, 0.5) + 1", "unknown command `LeftSum`"),
    ("Length(Axes(e)) + 1", f"`Length(Axes(e))`: {inside}"),
    ("Locus(Midpoint(A, B), B) + 1", f"`Locus(Midpoint(A, B), B)`: {inside}"),
    ('"x" + Locus(Midpoint(A, B), B)', f"`Locus(Midpoint(A, B), B)`: {inside}"))])

cases.write()
