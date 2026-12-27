"""Expression arguments: the operands GeoGebra evaluates before a geometry
command checks them (`CommandProcessor.resArgs`): point sums and multiples,
complex numbers, pairs of sliders, polar pairs, nested commands, list
elements, conditions and number expressions, in the 2D geometry,
transformation and measure commands; with drags, value moves, redefinitions,
undo, deletion, a file round trip, and the lines the reference refuses.
"""

from caselib import Cases, live_case, mv, setn

cases = Cases("expressionargs")

TRIANGLE = ["A = (1, 2)", "B = (4, 1)", "C = (2, 5)"]

# == points

cases.topic("points")

# The lines that were refused: sums and multiples of a point, a complex
# number.
cases.case("points", TRIANGLE + [
    "s = Segment(A + A, (2, 2))",
    "s2 = Segment(2A, A)",
    "M = Midpoint(1 + i, 3 + i)",
    "p = Polygon(0 + 0i, i, A)",
    "d = Distance(i, A)",
], [mv("A", 3, -1), mv("A", 0, 5), mv("A", -2, 1)])

# Lines through sums; a midpoint of multiples; a distance between sums.
cases.case("points", TRIANGLE + [
    "g = Line(A + B, B + C)",
    "h = PerpendicularBisector(2A, 2B)",
    "b = LineBisector(A + B, A + C)",
    "n = PerpendicularLine(Midpoint(A, B), g)",
    "M = Midpoint(2A, 2B)",
    "N = Midpoint(A + C, B + C)",
    "d = Distance(A + A, B + B)",
    "r = Ray(A + A, B)",
    "v = Vector(A, 2A)",
], [mv("A", 3, -1), mv("B", -2, 4), mv("C", 5, 5)])

# Complex numbers as points, also inside a nested command.
cases.case("points", TRIANGLE + [
    "M = Midpoint(1 + i, 3 + i)",
    "N = Midpoint(2 + 3i, -i)",
    "P = Center(Circle(2 + i, 5 + i))",
    "s = Segment(i, 2 + 3i)",
    "d = Distance(i, A)",
    "k = Circle(1 + i, 2)",
    "Q = Center(Circle(A + i, i))",
], [mv("A", 3, -1), mv("B", 0, 0)])

# == numbers of sliders

cases.topic("sliders")

# A pair of numbers, as a point.
cases.case("sliders", ["a = 2", "b = 3"] + TRIANGLE + [
    "s = Segment((a, b), B)",
    "M = Midpoint((a, b), A)",
    "d = Distance((a, b), A)",
    "g = Line(A, (a, b))",
    "k = Circle((a, b), 2)",
], [setn("a", 1), setn("b", -2), setn("a", 5), mv("A", 0, 0)])

# Number expressions for a radius and a path parameter.
cases.case("sliders", ["a = 2", "b = 3"] + TRIANGLE + [
    "g = Line(A, B)",
    "k = Circle(A, a + b)",
    "k2 = Circle(A, 2 a)",
    "k3 = Circle(A, a b)",
    "k4 = Circle(A, If(a > 1, 2, 3))",
    "n = Radius(Circle(A, a / b))",
    "P = Point(g, a / b)",
    "Q = Point(k, a / 4)",
], [setn("a", 4), setn("b", 1), setn("a", 0.5), mv("A", -1, 3)])

# A polar pair of a slider.
cases.topic("sliders")
cases.case("sliders", ["a = 2"] + TRIANGLE + [
    "M = Midpoint((a; 90°), B)",
    "s = Segment((a; 180°), A)",
    "d = Distance((a; 270°), A)",
    "k = Circle((a; 90°), 1)",
], [setn("a", 5), setn("a", 0.5), mv("A", -1, 3)])

# == number expressions

cases.topic("numbers")

# Transformations and measures that read a number.
cases.case("numbers", ["a = 2", "b = 3", "v = (1, 2)"] + TRIANGLE + [
    "g = Line(A, B)",
    "k = Circle(A, 3)",
    "q = Dilate(A, a / b, Midpoint(A, B))",
    "h = Shear(B, g, a)",
    "t = Stretch(B, g, b)",
    "u = Stretch(A, 2 v)",
    "T = Translate(A, a v)",
    "w = Trilinear(A, B, C, a, b, a + b)",
    "X = TriangleCenter(A, B, C, a)",
    "k2 = Circle(A, x(B))",
    "k3 = Circle(A, Distance(A, B))",
    "k4 = Circle(A, Element({2, 3}, 1))",
    "k5 = Circle(A, If(a > 1, 2, 3))",
    "R = Rotate(A, 90°, Midpoint(A, B))",
    "e = Ellipse(A, B, a + 1)",
    "r = Arc(k, a, a + b)",
    "sec1 = Sector(k, a, a + b)",
    "p = Intersect(g, k, 1 + 1)",
    "q2 = Intersect(g, k, a)",
], [setn("a", 1), setn("b", 4), mv("A", 0, 0), mv("B", 5, 3)])

# An angle is a number to the commands that take a `GeoNumberValue`.
cases.topic("numbers")
cases.case("numbers", TRIANGLE + [
    "g = Line(A, B)",
    "k = Circle(A, 90°)",
    "P = Point(g, 90°)",
    "h = Shear(B, g, 60°)",
    "t = Stretch(B, g, 45°)",
    "q = Dilate(A, 30°, B)",
    "w = Trilinear(A, B, C, 30°, 1, 1)",
    "r = Arc(k, 0°, 90°)",
    "R = Rotate(B, 45°, A)",
], [mv("A", 0, 0), mv("B", 5, 3)])

# == nested commands

cases.topic("nested")

# A command inside an argument.
cases.case("nested", TRIANGLE + [
    "g = Line(A, B)",
    "l = Line(Midpoint(A, B), C)",
    "P = Center(Circle(A, B))",
    "d = Distance(A, Midpoint(B, C))",
    "n = PerpendicularLine(Midpoint(A, B), g)",
    "Q = ClosestPoint(Line(A, C), 2B)",
    "M = Midpoint(Midpoint(A, B), C)",
    "m = Slope(Line(Midpoint(A, C), B))",
    "q = Polar(2C, Circle(A, 2))",
    "h = Length(Segment(A, Midpoint(B, C)))",
    "a = Area(TriangleCenter(A, B, C, 1) + (1, 1), B, C)",
], [mv("A", 3, -1), mv("B", -2, 4), mv("C", 5, 5)])

# Commands with several outputs.
cases.topic("nested")
cases.case("nested", TRIANGLE + [
    "k = Circle(A, 3)",
    "t = Tangent(2C, k)",
    "h = AngularBisector(Line(A, B), Line(A, C))",
    "Q = Intersect(Line(A, B), Circle(C, 4))",
    "F = Focus(Ellipse(A, B, C))",
    "w = Axes(Circle(A, 2))",
], [mv("A", 0, 0), mv("C", 5, 5)])

# A point on a path and in a region, a locus of a nested point.
cases.topic("nested")
cases.case("nested", TRIANGLE + [
    "k = Circle(Midpoint(A, B), 3)",
    "g = Line(A, C)",
    "P = Point(k)",
    "L = Locus(Midpoint(A, P), P)",
    "Q = PointIn(Circle(C, 2))",
    "R = ClosestPoint(Circle(C, 2), 2A)",
    "S = ClosestPoint(Line(A, B), Midpoint(B, C))",
    "n = PathParameter(Point(g, 0.5))",
], [mv("P", 4, 2), mv("A", 0, 0)])

# == lists and conditions

cases.topic("lists")

cases.case("lists", ["a = 2", "v = (1, 2)"] + TRIANGLE + [
    "l = {A, B, C}",
    "s = Segment(Element(l, 1), Element(l, 2))",
    "M = Midpoint(Element(l, 1), Element(l, 3))",
    "Q = Point(Element(l, 1), v)",
    "d = Distance(Element(l, 1), Element(l, 2))",
    "N = Midpoint(If(a > 1, A, B), C)",
    "k = Circle(Element(l, 2), 2)",
    "tg = Tangent(Element(l, 1), k)",
    "p = Polygon(Element(l, 1), Element(l, 2), Element(l, 3))",
], [setn("a", 0), mv("A", 3, -1), mv("B", -2, 4), setn("a", 3)])

cases.topic("lists")
cases.case("lists", TRIANGLE + [
    "l = {A, B, C}",
    "v = (1, 2)",
    "m = {2, 3}",
    "k = Circle(A, Element(m, 1))",
    "P = Point(Element(l, 1), v)",
    "L = First(l, 2)",
    "S = Segment(Element(L, 1), Element(Reverse(l), 1))",
    "w = Length(Segment(Element(l, 1), Element(l, 2)))",
    "n = Area(Polygon(Element(l, 1), Element(l, 2), Element(l, 3)))",
    "c = Circumference(Circle(Element(l, 1), 2))",
    "G = Centroid(Polygon(Element(l, 1), Element(l, 2), Element(l, 3)))",
    "u = UnitVector(Vector(Element(l, 1), Element(l, 2)))",
    "q = PolyLine(Element(l, 1), Element(l, 2), Element(l, 3))",
], [mv("A", 3, -1), mv("B", -2, 4)])

# == predicates

cases.topic("predicates")

cases.case("predicates", TRIANGLE + ["D = (6, 4)", "a = 2", "b = 3"] + [
    "g = Line(A, B)",
    "l = {A, B, C}",
    "b1 = AreCollinear(A, 2A, 3A)",
    "b2 = AreParallel(Line(A, B), g)",
    "b3 = ArePerpendicular(Line(A, B), PerpendicularLine(A, g))",
    "b4 = AreConcyclic(A, B, C, D)",
    "b5 = AreEqual(2A, A + A)",
    "b6 = AreEqual(a + b, 5)",
    "b7 = AreConcurrent(g, Line(A, C), PerpendicularLine(A, g))",
    "b8 = IsInRegion(2A, Circle(A, 3))",
    "b9 = AreEqual(Midpoint(A, B), Center(Circle(A, B)))",
    "b10 = AreCollinear(Midpoint(A, B), Midpoint(B, C), Midpoint(A, C))",
    "b11 = AreEqual(Element(l, 1), A)",
    "b12 = IsInRegion(Midpoint(A, B), Polygon(A, B, C))",
], [mv("A", 3, -1), mv("D", 2, 3), setn("a", 1)])

# == transformations

cases.topic("transforms")

cases.case("transforms", TRIANGLE + ["v = (1, 2)", "u = (3, 1)"] + [
    "g = Line(A, B)",
    "k = Circle(A, 3)",
    "T = Translate(2A, u + v)",
    "R = Rotate(2A, 45°, Midpoint(A, B))",
    "M = Reflect(2A, g)",
    "D = Dilate(2A, 2, Element({A, B}, 1))",
    "H = Shear(2A, g, 1)",
    "S = Stretch(2A, u + v)",
    "X = ApplyMatrix({{1, 0}, {0, 2}}, 2A)",
    "I = Reflect(A, Circle(Midpoint(A, B), 2))",
    "m = Mirror(2A, Element({A, B}, 2))",
    "L = Translate(g, u + v)",
    "K = Dilate(k, 2, B)",
    "pl = PolyLine(2A, A + A, C)",
], [mv("A", 3, -1), mv("B", -2, 4), mv("v", 2, -1)])

cases.topic("transforms")
cases.case("transforms", ["a = 2", "b = 3", "v = (1, 2)"] + TRIANGLE + [
    "g = Line(A, B)",
    "k = Circle(A, 3)",
    "T = Translate(2A, a v)",
    "D = Dilate(2A, a + b, B)",
    "H = Shear(2A, g, a)",
    "S = Stretch(2A, g, b / a)",
    "R = Rotate(2A, 90°, B)",
    "K = Dilate(k, a / b, B)",
    "q = Rotate(k, a, B)",
], [setn("a", 4), setn("b", 1), mv("A", 0, 0)])

# == conics

cases.topic("conics")

cases.case("conics", TRIANGLE + ["v = (1, 2)"] + [
    "l = {A, B, C}",
    "k = Circle(A + A, B)",
    "c1 = Circle(1 + i, 3 + i)",
    "e = Ellipse(A + v, B, 2C)",
    "h = Hyperbola(A + v, B, 2C)",
    "q = Parabola(2A, Line(A, B))",
    "k2 = Incircle(A + v, B, 2C)",
    "arc = CircularArc(2A, B, C)",
    "cs1 = CircularSector(A + v, B, C)",
    "sem = Semicircle(A + v, B)",
    "ca = CircumcircularArc(A + v, B, 2C)",
    "cs = CircumcircularSector(Element(l, 1), B, 2C)",
    "P = Center(Circle(A + A, B))",
    "n = Radius(Circle(A + A, B))",
    "a2 = Area(Circle(Element(l, 1), 2))",
    "c2 = Circumference(Circle(Element(l, 1), 2))",
], [mv("A", 3, -1), mv("C", 5, 5)])

cases.topic("conics")
cases.case("conics", TRIANGLE + ["v = (1, 2)"] + [
    "w = Conic(A + v, B + v, 2C, C + v, B)",
    "n = Eccentricity(Conic(A + v, B + v, 2C, C + v, B))",
    "e = Ellipse(A + v, B, 3)",
    "h = Hyperbola(A + v, B, 3)",
    "s = Semicircle(Element({A, B, C}, 1), Element({A, B, C}, 2))",
], [])

# == polygons

cases.topic("polygons")

cases.case("polygons", TRIANGLE + [
    "p = Polygon(A + A, B, C)",
    "n = Perimeter(Polygon(A + (1, 1), B, C))",
    "a = Area(Polygon(A + (1, 1), B, C))",
    "M = Centroid(Polygon(A + (1, 1), B, C))",
    "pl = PolyLine(2A, A + A, C)",
    "q = PolyLine(Element({A, B, C}, 1), Element({A, B, C}, 2), Element({A, B, C}, 3))",
], [mv("A", 3, -1), mv("B", -2, 4)])

cases.topic("polygons")
cases.case("polygons", ["a = 5"] + TRIANGLE + [
    "p = Polygon(A, B, a)",
    "q = Polygon(A, B, a + 0)",
    "w = Polygon(A, B, 5 + 0)",
], [mv("A", 3, -1), mv("B", -2, 4)])

# == vectors

cases.topic("vectors")

cases.case("vectors", TRIANGLE + ["v = (1, 2)", "u = (3, 1)"] + [
    "g = Line(A, B)",
    "w = Vector(A, 2A)",
    "w2 = Vector(2A)",
    "n = UnitVector(u + v)",
    "p = PerpendicularVector(Line(A, B))",
    "q = UnitOrthogonalVector(u + v)",
    "l = Line(2A, u + v)",
    "r = Ray(2A, v)",
    "d = Direction(Line(A, C))",
    "t = Translate(g, u + v)",
    "s = Segment(2A, A + v)",
    "Q = Point(A, u + v)",
    "m = UnitVector(Vector(Element({A, B, C}, 1), Element({A, B, C}, 2)))",
], [mv("A", 3, -1), mv("v", 2, -1), mv("B", -2, 4)])

# == measures

cases.topic("measures")

cases.case("measures", TRIANGLE + ["u = (3, 1)"] + [
    "g = Line(A, B)",
    "d1 = Distance(A, Midpoint(B, C))",
    "d2 = Distance(2A, g)",
    "d3 = Distance(Line(A, B), Line(A, C))",
    "d4 = Distance(Element({A, B}, 1), Element({A, B}, 2))",
    "l1 = Length(Segment(A, Midpoint(B, C)))",
    "l2 = Length(Vector(A, 2A))",
    "a1 = Area(Circle(A, 2))",
    "a2 = Area(TriangleCenter(A, B, C, 1), B, C)",
    "a3 = Area(A + A, B, C)",
    "p1 = Perimeter(Circle(A, 2))",
    "c1 = Circumference(Circle(A, 2))",
    "m = Slope(Line(2A, B))",
    "n = Radius(Circle(Midpoint(A, B), 2))",
    "ar = Angle(Line(A, B), Line(A, C))",
    "a4 = Angle(2A, B, C)",
    "a5 = Angle(Vector(A, B), u)",
], [mv("A", 3, -1), mv("B", -2, 4), mv("C", 5, 5)])

# == indexed labels and cells

cases.topic("labels")

cases.case("labels", TRIANGLE + [
    "A_1 = (5, 5)",
    "B1 = 3",
    "l = {A, B, C}",
    "s = Segment(A, A_1)",
    "M = Midpoint(A, A_1)",
    "k = Circle(A, B1)",
    "n = Distance(A, Element(l, 1))",
    "d = Distance(A, l(2))",
], [mv("A_1", -3, 2), setn("B1", 5), mv("A", 0, 0)])

# == lifecycle

cases.topic("lifecycle")

# Redefinitions to and from an expression argument: a point expression,
# and a point on a path whose parameter is an anonymous number object.
cases.case("lifecycle", TRIANGLE + [
    "a = 2",
    "g = Line(A, B)",
    "M = (A + B) / 2",
    "Q = Point(g, 0.25)",
], [
    {"action": "redefine", "line": "M = (A + A + B) / 3"},
    mv("A", 3, -1),
    {"action": "redefine", "line": "Q = Point(g, a / 4)"},
    setn("a", 4),
    {"action": "redefine", "line": "M = (0, 0)"},
    mv("A", 5, 5),
    {"action": "redefine", "line": "M = A + B"},
    mv("A", 1, 2),
    {"action": "redefine", "line": "Q = Point(g, 2 a)"},
])

# Undo takes a definition with expression arguments away, with what it made
# for them; undo and redo of a drag.
cases.case("lifecycle", TRIANGLE, [
    {"action": "add", "line": "s = Segment(A + A, (2, 2))"},
    {"action": "undo"},
    {"action": "add", "line": "M = Midpoint(1 + i, 3 + i)"},
    {"action": "undo"},
    mv("A", 3, -1),
    {"action": "undo"},
    {"action": "redo"},
    {"action": "add", "line": "s = Segment(A + A, (2, 2))"},
    {"action": "add", "line": "M = Midpoint(1 + i, 3 + i)"},
])

# Deleting a slider an argument reads, an input point, and the output.
cases.case("lifecycle", TRIANGLE + [
    "a = 2",
    "s = Segment(A + A, (a, a + 1))",
    "M = Midpoint(1 + i, 3 + i)",
    "d = Distance(A, B)",
], [
    mv("A", 3, -1),
    {"action": "delete", "label": "a"},
    mv("A", 5, 5),
    {"action": "delete", "label": "A"},
    mv("B", 0, 0),
    {"action": "delete", "label": "M"},
])

# Saved to a file and opened again.
cases.case("lifecycle", ["a = 2", "v = (1, 2)"] + TRIANGLE + [
    "s = Segment(A + A, (a, 2))",
    "M = Midpoint(Midpoint(A, B), C)",
    "k = Circle(A + v, a + 1)",
    "g = Line(2A, v)",
    "t = Tangent(2C, k)",
    "p = Polygon(0 + 0i, i, A)",
    "d = Distance(i, A)",
    "l = PerpendicularBisector(A + A, B + B)",
    "q = Dilate(A, a / 2, Midpoint(A, B))",
], [
    mv("A", 3, -1),
    {"action": "reload_ggb"},
    setn("a", 4),
    mv("B", -2, 4),
    {"action": "reload_ggb"},
])

# == refused

cases.topic("refused")

# An argument of the wrong kind is refused as typed and creates nothing:
# the error names the argument as written.
cases.case("refused", TRIANGLE + [
    "a = 2",
    "b = 3",
    "f(x) = x^2",
    "v = (1, 2)",
    "l = {A, B}",
    "k = Circle(A, 3)",
], [
    {"action": "reject", "line": "M = Midpoint(A, 2)",
     "error": "`2` is a number, expected a point"},
    {"action": "reject", "line": "M = Midpoint(A, f)",
     "error": "`f` is a function, expected a point"},
    {"action": "reject", "line": "M = Midpoint(A, x(A))",
     "error": "`x(A)` is a number, expected a point"},
    {"action": "reject", "line": "s = Segment(v + v, A)",
     "error": "`v + v` is a vector, expected a point"},
    {"action": "reject", "line": "p = Polygon(A, B, l)",
     "error": "`l` is a list, expected a point"},
    {"action": "reject", "line": "p = Polygon(A, B, f)",
     "error": "`f` is a function, expected a point"},
    {"action": "reject", "line": "k2 = Circle(A, l)",
     "error": "`l` is a list, expected a point"},
    {"action": "reject", "line": "M = Center(f)",
     "error": "`f` is a function, expected a circle or segment"},
    {"action": "reject", "line": "M = Center(Midpoint(A, B))",
     "error": "`Midpoint(A, B)` is a point, expected a circle or segment"},
    {"action": "reject", "line": "M = Midpoint(A, Z)",
     "error": "unknown object `Z`"},
    {"action": "reject", "line": "m = Slope(x(A))",
     "error": "`x(A)` is a number, expected a line or segment or ray or function"},
    {"action": "reject", "line": "n = Length(a + b)",
     "error": "`a + b` is a number, expected a segment or point or locus"},
    {"action": "reject", "line": "M = Midpoint(A + A, Element(l, 1), C)",
     "error": "`Midpoint` does not take 3 argument(s)"},
    {"action": "reject", "line": "s = Segment(A, (1, 2, 3))",
     "error": "cannot evaluate command input `(1, 2, 3)`"},
    {"action": "reject", "line": "Q = Intersect(A, B)",
     "error": "cannot intersect a point with a point"},
])

# An equation that ends with a call is an equation, not a call.
cases.topic("equations")
for line in (
    "t = Tangent(P, x^2 + y^2 = y(P))",
    "w = Radius(x^2 + y^2 = y(P))",
    "W = Center(x^2 + y^2 = y(P) x)",
    "W = Intersect(r, y = y(P))",
    "W = Intersect(y = y(P) + x, x = x(A))",
    "W = Intersect(r, x^2 + y^2 = y(P))",
    "w = Distance(A, x + y = y(P))",
    "w = Distance(A, y = x(P) x + y(P))",
    "w = Slope(y = Distance(A, P) x)",
    "W = Reflect(A, y = y(P) x)",
    "F = Focus(x^2 + 2y^2 = y(P))",
):
    cases.case("equations", ["A = (1, 2)", "B = (4, 1)", "P = (0, 5)", "r = Line(A, P)", line],
               [mv("P", 3, 4), {"action": "reload_ggb"}, mv("P", 3, -1), mv("P", -2, 3)])

# == shapes: a segment, polygon, polyline, arc or sector where a command or
# a range takes a number (`GeoNumberValue`)

OBJECTS = {
    "A": "A = (1, 2)",
    "B": "B = (4, 3)",
    "C": "C = (0, 6)",
    "l": "l = Line(A, B)",
    "r": "r = Ray(A, B)",
    "s": "s = Segment(A, B)",
    "o": "o = Segment(A, C)",
    "p": "p = Polygon(A, B, C)",
    "q": "q = PolyLine(A, B, C)",
    "d": "d = CircularArc(A, B, C)",
    "e": "e = CircularSector(A, B, C)",
    "k": "k = Circle(A, 1)",
    "b": "b = true",
    "t": "t = 3",
    "c": "c: y = x^2 - x(B)",
    "g": "g: x^2 + y^2 = x(B)",
    "f": "f(x) = x^2 - 4",
    "h": "h(x, y) = x^2 + y - x(A)",
    "i": "i: x + y < x(B)",
    "j": "j = Curve(t2 + x(A), t2^2, t2, 0, 2)",
}
EDITS = [mv("B", 5, 1), mv("B", 1, 2), mv("B", 3, 5), {"action": "undo"}, {"action": "undo"}, {"action": "redo"},
         {"action": "reload_ggb"}, mv("B", 2, -1)]
SHORT = [mv("B", 5, 1), mv("B", 1, 2), {"action": "undo"}, {"action": "reload_ggb"}]


def live(topic, lines, edits=EDITS):
    live_case(cases, topic, OBJECTS, lines if isinstance(lines, list) else [lines], edits)


cases.topic("shapes")
for shape in "spqdeb":
    for line in ("Dilate(A, %)", "Rotate(A, %)", "Rotate(A, %, B)", "Segment(A, %)", "Circle(A, %)", "Integral(f, 0, %)",
                 "Sequence(n, n, 1, %)", "Root(f, 0, %)", "Tangent(%, f)"):
        live("shapes", "u = " + line.replace("%", shape), EDITS if shape == "s" else SHORT)
for line in (
    "u = Dilate(A, s, B)", "u = Dilate(l, s)", "u = Polygon(A, B, s)", "u = Polygon(A, B, p)", "u = Ellipse(A, B, s)",
    "u = Ellipse(A, C, s)", "u = Hyperbola(A, C, o)", "u = Point(k, s)", "u = Angle(A, B, s)", "u = Angle(s)",
    "u = CircularArc(A, B, s)", "u = Circle(A, p)", "u = Circle(l, s)", "u = Circle(A, B, s)",
    "u = LowerSum(f, 0, s, 4)", "u = UpperSum(f, 0, 2, s)", "u = TrapezoidalSum(f, s, 5, 4)",
    "u = LeftSum(f, 0, s, 4)", "u = RectangleSum(f, 0, s, 4, 0.5)", "u = Integral(f, s, 5)",
    "u = IntegralBetween(f, l, 0, s)", "u = NIntegral(f, 0, s)", "u = Integral(f, 0, s, true)",
    "u = Extremum(f, -1, s)", "u = Function(f, 0, s)", "u = Function(f, s, 5)", "u = Root(f, s)", "u = Roots(f, 0, s)",
    "u = Derivative(f, s)", "u = Tangent(p, f)", "u = Curve(n, n^2, n, 0, s)", "u = Slider(0, s)",
    "u = Sequence(s)", "u = Sequence(n, n, s, 6)", "u = Sequence(n, n, 1, 5, s)", "u = Sequence(1, s)", "u = Sequence(1, 5, s)",
    "u = Sequence(n s, n, 1, s)", "u = Sequence(s, n, 1, 3)", "u = Sum(n, n, 1, s)", "u = Product(n, n, 1, s)",
    "u = Mod(s, 2)", "u = Max(s, p)", "u = Min(s, 2)", "u = Element({1, 2, 3, 4}, s)", "u = Take({1, 2, 3, 4}, s)",
    "u = First({1, 2, 3, 4}, s)", "u = Last({1, 2, 3, 4}, s)", "u = Length(s)", "u = Translate(A, s)", "u = Rotate(l, s)",
    "u = Shear(p, l, s)", "u = Stretch(p, l, s)", "u = Vector(A, s)", "u = Binomial(5, s)",
    "u = Point(A, s)", "u = Semicircle(A, s)", "u = Line(A, s)", "u = Midpoint(A, s)", "u = RegularPolygon(A, B, s)",
    "u = Incircle(A, B, s)", "u = Segment(s, A)", "u = Normal(0, s, 1)", "u = Radius(s)", "u = Slope(s)", "u = Area(s)",
    "u = SlopeField(s)", "u = Length(f, 0, s)", "u = Length(f, A, s)",
):
    live("shapes", line, SHORT)
live("shapes", ["u = Dilate(A, s)", "w = Segment(u, B)"], [
    {"action": "delete", "label": "s"}, {"action": "undo"}, {"action": "redo"}, {"action": "undo"}, mv("B", 2, 2)])
live("shapes", ["u = Dilate(A, s)"], [
    {"action": "redefine", "line": "s = Segment(B, (0, 0))"}, mv("B", 2, 2), {"action": "undo"}, {"action": "undo"},
    {"action": "redo"}, {"action": "reload_ggb"}])
live("shapes", ["u = Sequence(n, n, 1, s)"], [
    {"action": "delete", "label": "s"}, {"action": "undo"}, {"action": "redo"}, {"action": "undo"}, mv("B", 2, 2)])

# == lines: a line or a conic y = f(x) where a command takes a function
# (`isRealValuedFunction`)

cases.topic("lines")
VERTICAL = [mv("B", 5, 1), mv("B", 1, 5), mv("B", 3, 5), {"action": "undo"}, {"action": "undo"}, {"action": "redo"},
            {"action": "reload_ggb"}, mv("B", 2, -1)]
BRIEF = [mv("B", 5, 1), mv("B", 1, 5), {"action": "undo"}, {"action": "reload_ggb"}]
for name in ("l", "r", "s", "xAxis", "c", "g", "k", "t", "p", "d"):
    for line in ("Integral(%, 0, 2)", "Integral(%)", "IntegralBetween(f, %, 0, 1)", "IntegralBetween(%, f, 0, 1)",
                 "LowerSum(%, 0, 2, 4)", "Root(%)", "Extremum(%)", "Function(%, 0, 2)", "Tangent(1, %)", "Tangent(A, %)",
                 "Derivative(%)"):
        live("lines", "u = " + line.replace("%", name), BRIEF)
for name in "lsc":
    for line in (
        "UpperSum(%, 0, 2, 4)", "LeftSum(%, 0, 2, 4)", "RectangleSum(%, 0, 2, 4, 0.5)", "TrapezoidalSum(%, 0, 2, 4)",
        "Integral(%, 0, 2, true)", "Integral(%, 0, 2, false)", "NIntegral(%, 0, 2)", "Integral(%, x)", "Root(%, 0)",
        "Root(%, -5, 5)", "Roots(%, -9, 5)", "ComplexRoot(%)", "Extremum(%, -1, 5)", "TurningPoint(%)", "InflectionPoint(%)",
        "Slope(%)", "Derivative(%, 2)", "NDerivative(%)", "Asymptote(%)",
        "RemovableDiscontinuity(%)",
        "Root(%, f)", "Intersect(%, f)", "Intersect(%, f, 0, 5)", "Degree(%)", "Coefficients(%)",
        "Max(%, 0, 2)", "Min(%, 0, 2)", "%(2)", "Limit(%, 1)", "Translate(%, (1, 1))", "Vertex(%)", "Point(%)",
        "Numerator(%)", "Invert(%)", "PathParameter(%)",
        "Tangent(l, %)", "Tangent(B, %)", "Tangent(2, %)", "Tangent(%, f)", "Tangent(%, g)", "Tangent(%, c)",
    ):
        live("lines", "u = " + line.replace("%", name), BRIEF)
for source, line in (("l", "u = Integral(l, 0, 2)"), ("c", "u = Root(c)"), ("l", "u = Tangent(1, l)")):
    live("lines", line, [{"action": "delete", "label": source}, {"action": "undo"}, {"action": "redo"},
                         {"action": "undo"}, mv("B", 2, 2)])
live("lines", "u = Integral(l, 0, 2)", [
    {"action": "redefine", "line": "l = Line(B, (0, 0))"}, mv("B", 2, 2), {"action": "undo"}, {"action": "undo"},
    {"action": "redo"}, {"action": "reload_ggb"}])
for line in ("u = Slope(t)", "u = Slope(z)", "u = Slope(tt)", "u = Integral(t, 0, 2)", "u = Root(t)", "u = Tangent(1, t)",
             "u = Extremum(t)", "u = Slope(x)", "u = Slope(y)", "u = Slope(2 t)", "u = Slope(ty)", "u = Derivative(t)",
             "u = Slope(a)", "u = Slope(t)"):
    live_case(cases, "lines", {}, [line, "t = 3"], [{"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])

# == copies: `m = a` of a named object (`AlgebraProcessor.processExpressionNode`)

cases.topic("copies")
for name in ("l", "r", "s", "o", "p", "q", "d", "e", "k", "c", "g", "f", "h", "i", "j", "xAxis", "yAxis", "b", "A"):
    live("copies", f"m = {name}", VERTICAL)
for name in "lrjhifskd":
    live("copies", [f"m = {name}", "w = m"], [{"action": "delete", "label": name}, {"action": "undo"}, {"action": "redo"},
                                             {"action": "undo"}, mv("B", 2, 2)])
for name in "lrsj":
    live("copies", [f"m = {name}", "P = Point(m)"])
for lines in (["m = l", "u = Slope(m)"], ["m = l", "P = Intersect(m, c)"], ["m = h", "u = m(1, 2)"], ["m = l", "u = m(2)"],
              ["m = r", "w = PerpendicularLine(A, m)"], ["m = j", "P = m(1)"], ["m = s", "u = m + 1"], ["m = p", "u = 2m"],
              ["m: l"], ["m(x) = l"], ["m = (l)"], ["m = 1 l"], ["m = -l"], ["m = l + 0"], ["m = c + 0"], ["m = s 1"]):
    live("copies", lines)
live("copies", ["m = l"], [{"action": "redefine", "line": "m = r"}, mv("B", 2, 2), {"action": "undo"}, {"action": "undo"},
                           {"action": "redo"}, {"action": "redo"}])
live("copies", ["m = l"], [{"action": "redefine", "line": "m = Line(B, C)"}, mv("B", 2, 2), {"action": "undo"},
                           {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])
live("copies", ["m = l"], [{"action": "redefine", "line": "l = Segment(A, B)"}, mv("B", 2, 2), {"action": "undo"},
                           {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])
live("copies", ["m = l"], [{"action": "redefine", "line": "l = Line(B, C)"}, mv("B", 2, 2), {"action": "undo"},
                           {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])

# GeoVec3D offsets and the labelled ends of a translated segment.
cases.topic("offsets")
for source in ("A", "s", "k", "c"):
    for offset in ("C", "(1, 1)", "Vector(B, C)", "l", "s", "r"):
        live("offsets", f"u = Translate({source}, {offset})", SHORT)
live("offsets", ["u = Translate(s, C)", "M = Midpoint(u)", "X = Midpoint(A', B')"], VERTICAL)
live("offsets", ["u = Translate(s, C)", "v = Translate(s, B)"], BRIEF)
live("offsets", "u = Translate(Segment(A, (1, 3)), C)", BRIEF)
live("offsets", "u = Translate(s, C)", [{"action": "delete", "label": "B"}, {"action": "undo"},
                                      {"action": "redo"}, {"action": "undo"}, {"action": "reload_ggb"}])

for offset in ("C", "(1, 1)", "Vector(B, C)"):
    for target in ("A", "B", "s", "A'", "u"):
        cases.case("offsets", [OBJECTS[k] for k in ("A", "B", "C", "s")],
                   [{"action": "run", "line": f"u = Translate(s, {offset})"},
                    {"action": "delete", "label": target}, {"action": "undo"}, {"action": "redo"},
                    {"action": "undo"}, {"action": "reload_ggb"}])
        cases.cases[-1]["track_live_labels"] = True

# A graph and a numeric interval are different overloads of CmdIntegral.
cases.topic("intervals")
for arg in ("l", "r", "s", "q", "e", "p", "d", "b"):
    live("intervals", f"u = IntegralBetween(f, {arg}, 0, 0)", SHORT)
    live("intervals", f"u = Integral({arg}, 0, 0)", SHORT)
for rhs in ("x^2 - 4", "x^3 - 8", "x^3 + 8", "x^4 - 16", "x^2 + 4", "x^2 - 1", "x^2 - x(B)"):
    live("intervals", [f"v(x) = {rhs}", "u = Root(v, 0)"], BRIEF)

# All four polar contacts can sort into two outer slots. The updates
# through a shared point and two independent parameters exercise both orders.
cases.topic("commonorder")
for start in (1, 2, 4, 5):
    for radius in ("x(B)", "4", "5"):
        for order in ("c, g", "g, c"):
            cases.case("commonorder", [f"B = ({start}, 3)", "c: y = x^2 - x(B)",
                                       f"g: x^2 + y^2 = {radius}"],
                       [{"action": "run", "line": f"u = Tangent({order})"}] +
                       [mv("B", n, 4) for n in (5, 1, 4, 3, 5)] +
                       [{"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])
            # At first contact the command may have no labelled output.
            cases.cases[-1]["track_live_labels"] = True

# The conic helper also watches the first operand. A first contact
# following an empty command can therefore get its permutation in the
# same cascade when that conic changes.
cases.topic("firstcontact")
for a, b, moves in (("x(B)", "4", (1, 4, 3, 5)), ("5", "x(B)", (30, 5, 6, 4)),
                    ("5", "x(B)", (5, 6, 30, 4)), ("x(B)", "4", (4, 3, 1, 5))):
    for order in ("c, g", "g, c"):
        for again in (False, True):
            start = 5 if a == "x(B)" else 4
            script = [f"B = ({start}, 3)", f"c: y = x^2 - {a}", f"g: x^2 + y^2 = {b}"]
            steps = [{"action": "run", "line": f"u = Tangent({order})"}] + [mv("B", moves[0], 4)]
            if again:
                steps.append(mv("B", moves[0], 5))
            steps.extend(mv("B", x, 4) for x in moves[1:])
            steps.extend([{"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])
            cases.case("firstcontact", script, steps)
            cases.cases[-1]["track_live_labels"] = True

# Short XML commands can omit nonconsecutive undefined slots.
cases.topic("limited")
for command, start, end in (("CircularArc", "(1, 0)", "(0, 1)"),
                            ("CircularSector", "(0, -1)", "(1, 0)"),
                            ("CircularSector", "(-1, -1)", "(1, 0)"),
                            ("CircularArc", "(1, 0)", "(-1, -1)"),
                            ("CircularArc", "(1, 1)", "(1, -1)"),
                            ("CircularArc", "(1, -1.5)", "(1, 1.5)"),
                            ("CircularArc", "(1, 0)", "(1, 1.8)")):
    shapes = ["O = (0, 0)", f"A = {start}", f"B = {end}", f"c = {command}(O, A, B)",
              "D = (4, 0)", "d = Circle(D, 1)"]
    for how in ([], [mv("D", 4, -2)]):
        steps = [{"action": "run", "line": "t = Tangent(c, d)"}] + how
        steps.extend([{"action": "reload_ggb"}, mv("D", 4, 1), {"action": "undo"}, {"action": "redo"}])
        cases.case("limited", shapes, steps)
        cases.cases[-1]["track_live_labels"] = True

# The helper can make a repeated inner line visible when the saved
# construction of two touching circles is read. Undo reads it too.
cases.topic("touching")
for x in (4, 6):
    for edits in ([{"action": "reload_ggb"}], [mv("B", 6.5, 0), {"action": "undo"}],
                  [{"action": "delete", "label": "t_{2}"}, {"action": "undo"}]):
        cases.case("touching", ["A = (0, 0)", "B = (3.5, 0)", "c = Circle(A, 3)",
                               "d = Circle(B, 1)", "Z = (9, 9)"],
                   [{"action": "run", "line": "t = Tangent(c, d)"}, mv("B", x, 0)] + edits)
        cases.cases[-1]["track_live_labels"] = True
for radius in ("2", "2.5"):
    cases.case("touching", ["A = (0, 0)", "B = (1, 0)", "Z = (9, 9)",
                           "c = Circle(A, 3)", "d = Circle(B, 1)"],
               [{"action": "run", "line": "t = Tangent(c, d)"}, mv("B", 3.5, 0),
                {"action": "run", "line": "q = Slope(t)"},
                {"action": "run", "line": f"c = Circle(A, {radius})"},
                {"action": "undo"}, {"action": "redo"}])
    cases.cases[-1]["track_live_labels"] = True

# The end of an arc can move without changing its matrix. Later moves
# of the other conic observe the resulting contact order.
cases.topic("arcmove")
for command in ("CircularArc", "CircularSector"):
    for end in ("(0, -1)", "(1, 1)", "(1, -1)", "(-1, -1)"):
        cases.case("arcmove", ["O = (0, 0)", "A = (1, 0)", f"B = {end}", f"c = {command}(O, A, B)",
                              "D = (4, 0)", "d = Circle(D, 1)"],
                   [{"action": "run", "line": "t = Tangent(c,d)"}, mv("B", 1, 0.1),
                    mv("B", 0, 1), mv("D", 3, 1), mv("D", 5, -2), {"action": "reload_ggb"},
                    mv("B", -1, 0), {"action": "undo"}, {"action": "redo"}])
        cases.cases[-1]["track_live_labels"] = True

# The very first save of the scripts in commontangents-arc and
# outlying-commontangent. Check which hidden outputs acquire names,
# including when a later object has the first default name.
cases.topic("contactnames")
for shapes in (["O = (0, 0)", "A = (1, 0)", "B = (0, 1)", "k = CircularArc(O, A, B)",
                "D = (4, 0)", "r = 1", "d = Circle(D, r)"],
               ["O = (0, 0)", "A = (4, 0)", "B = (-4, 0)", "k = CircularArc(O, A, B)",
                "D = (6, 0)", "E = (7, 0)", "d = Circle(D, E)"]):
    for more in ([], ["f = Line(O, D)"], ["f = 7", "g = Line(O, D)", "p = f + 2"]):
        cases.case("contactnames", shapes + ["t = Tangent(k, d)"] + more,
                   [{"action": "reload_ggb"}, {"action": "reload_ggb"}, mv("D", 5, -2)])
        cases.cases[-1]["track_live_labels"] = True

# Reloading the contacts at undo can affect which of two inner
# lines disappears at the next exact tangency. Exercise both orders.
for radii in [("1.5", "2"), ("2", "1.5"), ("1", "2"), ("2", "1")]:
    touch = float(radii[0]) + float(radii[1])
    for start, middle in [(3, 2), (2, 1), (1, 2)]:
        cases.case("contactundo", ["A = (0, 0)", f"B = ({start}, 0)", f"c = Circle(A, {radii[0]})",
                                   f"d = Circle(B, {radii[1]})"],
                   [{"action": "run", "line": "t = Tangent(c, d)"}, mv("B", middle, 0),
                    {"action": "run", "line": "N = (1, 0)"}, {"action": "undo"},
                    mv("B", 8, 0), mv("B", touch, 0), mv("B", 6, 0)])
        cases.cases[-1]["track_live_labels"] = True

# A free variable and the product of repeated bound labels have different meanings.
cases.topic("boundnames")
for arg in ("tt", "ttt", "2 t"):
    for expr in ("Slope({})", "Derivative({})", "Root({})", "Integral({}, 0, 1)"):
        cases.case("boundnames", ["t = 3"], [{"action": "run", "line": "u = " + expr.format(arg)},
                  setn("t", -2), {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])
        cases.cases[-1]["track_live_labels"] = True
for expr in ("Slope(tt)", "Derivative(tt)", "Root(tt)", "Integral(tt, 0, 1)"):
    cases.case("boundnames", ["t = 3", "tt = 5"], [{"action": "run", "line": "u = " + expr},
               setn("tt", -2), {"action": "undo"}, {"action": "reload_ggb"}])
    cases.cases[-1]["track_live_labels"] = True
for expr in ("Slope(2 t)", "Slope(tt)", "Integral(tt, 0, 1)"):
    live_case(cases, "boundnames", {}, ["u = " + expr, "t = 3"],
              [{"action": "reload_ggb"}, {"action": "run", "line": "v = " + expr}])

# CmdIntegral tries two graphs first, then bounds with an evaluate flag, then three numbers.
cases.topic("overloads")
for command in ("Integral", "IntegralBetween", "NIntegral"):
    for args in ("f, l, 0, 1", "f, s, 0, 1", "f, r, 0, 1", "f, c, 0, 1", "f, p, 0, 1",
                 "f, s, 3, true", "f, s, 3, b", "f, s, 0, 1, true", "l, s, 0, 1", "s, 0, 1", "f, 2, 0, 1"):
        live("overloads", f"u = {command}({args})", SHORT)
for offset in ("(t, 0)", "(2 t, -t)", "Vector((t, 1))", "Vector(A, (t, 0))"):
    for target in ("s", "A'", "u"):
        cases.case("overloads", [OBJECTS[v] for v in ("A", "B", "s", "t")], [
            {"action": "run", "line": f"u = Translate(s, {offset})"}, setn("t", 4),
            {"action": "reload_ggb"}, {"action": "delete", "label": target},
            {"action": "undo"}, {"action": "redo"}, {"action": "undo"}, mv("B", 2, 2)])
        cases.cases[-1]["track_live_labels"] = True

cases.write()
