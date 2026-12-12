"""Geometry kernel parity: points projected onto hyperbolas and parabolas
(`GeoConicND.pointChangedUnlimited`), tangents at a point written `c(t)`
(`AlgoTangentCurve`), and implicit curves as paths.
"""

from caselib import Cases, mv, setn

cases = Cases("geomkernel")

# == conic paths

cases.topic("hyperbolapath")

# A point on a hyperbola dragged into every quadrant, near and far; the
# closest point of a free point; the parameter of the point.
cases.case("hyperbolapath", [
    "h: x^2 / 4 - y^2 = 1",
    "P = Point(h)",
    "A = (3, 2)",
    "C = ClosestPoint(h, A)",
    "t = PathParameter(P)",
    "d = Distance(A, h)",
], [mv("P", 3, 2), mv("P", -3, 2), mv("P", -2.5, -3), mv("P", 4, -0.5),
    mv("P", 0.2, 5), mv("P", -9, 0.3), mv("A", -1, -4), mv("A", 7, 0.1)])

# A rotated and shifted hyperbola.
cases.case("hyperbolapath", [
    "h: 3x^2 + 2x y - y^2 + x - 2y = 4",
    "P = Point(h)",
    "A = (1, 5)",
    "C = ClosestPoint(h, A)",
    "t = PathParameter(P)",
], [mv("P", 1, 5), mv("P", -4, 1), mv("P", 2, -3), mv("P", 6, 6), mv("A", -3, -2)])

cases.topic("parabolapath")

cases.case("parabolapath", [
    "p: y^2 = 4x",
    "P = Point(p)",
    "A = (5, 1)",
    "C = ClosestPoint(p, A)",
    "t = PathParameter(P)",
    "d = Distance(A, p)",
], [mv("P", 5, 1), mv("P", 3, -4), mv("P", -2, 0.5), mv("P", 0.5, 0),
    mv("P", 9, 0), mv("A", -1, 3), mv("A", 20, -7)])

cases.case("parabolapath", [
    "p: x^2 - 2x y + y^2 - 4x - 6y = 0",
    "P = Point(p)",
    "A = (2, 1)",
    "C = ClosestPoint(p, A)",
    "t = PathParameter(P)",
], [mv("P", 2, 1), mv("P", -3, 4), mv("P", 8, 2), mv("A", 0, -5)])

# == tangents of curves

cases.topic("curvetangent")

# `c` crosses itself at the origin (t = 1 and t = -1); `c(k)` names the
# branch.
cases.case("curvetangent", [
    "c = Curve(t^2 - 1, t^3 - t, t, -2, 2)",
    "k = 1",
    "A = c(k)",
    "B = c(-1)",
    "s = Tangent(A, c)",
    "u = Tangent(B, c)",
], [setn("k", -1), setn("k", 0.5), setn("k", 3)])

cases.case("curvetangent", [
    "c = Curve(3cos(t), 2sin(t), t, 0, 2pi)",
    "k = 0.7",
    "A = c(k)",
    "s = Tangent(A, c)",
    "m = Slope(s)",
], [setn("k", 2), setn("k", -1)])

# == implicit curves as paths

cases.topic("implicitpath")

# `GeoImplicitCurve.getLocus`: the quadtree trace of the curve in the view,
# the locus a point is projected onto, then `polishPointOnPath`. The path
# parameter of such a point is left out: two recordings of the same moves
# gave 0.5236842105263158 and 1.0 for it.
cases.case("implicitpath", [
    "c: x^4 + 2x^2 y^2 - 4x^2 + 3.6x + y^4 - 4y^2 = 0.81",
    "A = (0.55708, -0.2547)",
    "C = ClosestPoint(c, A)",
    "P = Point(c)",
    "u = 0.3",
    "Q = Point(c, u)",
], [mv("P", 0.5, 0.3), mv("P", -1.5, 1.2), mv("P", 0.6, -0.4), mv("P", -2, -2),
    mv("A", 0.55708, 0.20383), mv("A", -1, 3), setn("u", 0.8), setn("u", 0.05)])

# A cubic with two branches.
cases.case("implicitpath", [
    "k: y^2 = x^3 - x + 1",
    "S = Point(k)",
    "B = (2, -3)",
    "E = ClosestPoint(k, B)",
], [mv("S", 1, 2), mv("S", -1, 0.5), mv("S", 3, -5), mv("B", -2, 0), mv("B", 0, 1)])

# A product equal to 0: each factor is traced on its own
# (`GeoImplicitCurve.updateFromFactors`).
cases.case("implicitpath", [
    "f: (x^2 + y^2 - 4)(x - y) = 0",
    "R = Point(f)",
    "B = (3, 1)",
    "E = ClosestPoint(f, B)",
], [mv("R", 1, 1.2), mv("R", -1.5, 1.5), mv("R", 4, 3), mv("B", -1, -3)])

cases.case("implicitpath", [
    "g: x^3 + y^3 = 3x y",
    "P = Point(g)",
    "M = Midpoint(P, (0, 0))",
    "L = Locus(M, P)",
    "n = Length(L)",
], [mv("P", 1.5, 1.4), mv("P", -1, 0.6)])

# `Distance`, `ClosestPoint` with the point first and `Intersect(path, point)`
# (`AlgoDistancePointObject`, `AlgoIntersectPathPoint`) on an implicit curve.
cases.case("implicitpath", [
    "h: x^4 + y^4 = 5",
    "A = (2, 1)",
    "d = Distance(A, h)",
    "e = Distance(h, A)",
    "C = ClosestPoint(A, h)",
    "P = Point(h)",
    "I = Intersect(h, P)",
    "J = Intersect(A, h)",
    "K = Intersect(C, h)",
], [mv("A", -1, 3), mv("A", 0.5, 0.2), mv("P", 1, -2), mv("A", 1.4, 1.2)])

# The forms of `CommandsTest` 1167 and 1170: the curve written inline,
# unlabelled.
cases.case("implicitpath", [
    "B = ClosestPoint(x^4 + 2x^2 y^2 - 4x^2 + 3.6x + y^4 - 4y^2 = 0.81, (0.55708, -0.2547))",
    "C = ClosestPoint(x^4 + 2x^2 y^2 - 4x^2 + 3.6x + y^4 - 4y^2 = 0.81, (0.55708, 0.20383))",
], [])

# == closest points on other paths

cases.topic("closestpath")

# A Boolean function and a list of segments as paths of `ClosestPoint` and
# `Distance`.
cases.case("closestpath", [
    "f(x) = x > 1",
    "B = (3, 4)",
    "E = ClosestPoint(f, B)",
    "e = Distance(B, f)",
    "F = ClosestPoint(B, f)",
    "l = {Segment((0, 0), (2, 0)), Segment((2, 0), (2, 3))}",
    "G = ClosestPoint(l, B)",
    "g = Distance(B, l)",
    "H = ClosestPoint(B, l)",
], [mv("B", -1, -2), mv("B", 1.5, 0.5), mv("B", 0.5, 3)])

cases.write()
