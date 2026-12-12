"""Geometry parity, second round: points with an infinite coordinate, lists
as paths, points on parts of general conics and the other rows of the
geometry sections of DIFFERENCES.md.
"""

from caselib import Cases, mv, setn

cases = Cases("geomrest")

# == infpoint

# `GeoPoint.updateCoords`: a point with weight 1 and an infinite coordinate is
# finite and defined (`isEpsilon(1, x, y)` is false). The harness writes such
# a point as undefined, so its coordinates are read through numbers.
cases.topic("infpoint")
cases.case("infpoint", [
    "f(x) = ln(x)",
    "A = Point(f)",
    "a = x(A)",
    "b = y(A)",
    "d = IsDefined(A)",
    "p = PathParameter(A)",
    "e = Distance(A, (1, 1))",
    "B = A + (1, 1)",
    "c = y(B)",
    "t = Text(A)",
], [mv("A", 2, 5), mv("A", 0, 3), mv("A", -1, 2), mv("A", 3, 0)])

cases.case("infpoint", [
    "g(x) = -1 / x^2",
    "A = Point(g)",
    "a = x(A)",
    "b = y(A)",
    "d = IsDefined(A)",
    "M = Midpoint(A, (1, 1))",
    "m = y(M)",
    "s = Segment(A, (1, 1))",
    "l = Line(A, (1, 1))",
    "k = IsDefined(l)",
], [mv("A", 1, 1), mv("A", 0, 0)])

cases.case("infpoint", [
    "u = 0",
    "A = (u, ln(u))",
    "B = (1 / u, 2)",
    "a = y(A)",
    "b = x(B)",
    "d = IsDefined(A)",
    "e = IsDefined(B)",
    "C = A + B",
    "c = IsDefined(C)",
    "t = Text(B)",
], [setn("u", 1), setn("u", 0)])

# == closestlist

# `GeoList.pointChanged` and `GeoList.distance`: every element that is a path.
cases.topic("closestlist")
cases.case("closestlist", [
    "c = Ellipse((0, 0), (4, 0), 3)",
    "f(x) = x^2 - 5",
    "U = (6, 6)",
    "V = (8, 6)",
    "W = (7, 9)",
    "poly = Polygon(U, V, W)",
    "L = {c, f, poly}",
    "P = (1, 7)",
    "Q = ClosestPoint(L, P)",
    "d = Distance(P, L)",
], [mv("P", 7, 10), mv("P", 2, 0.5), mv("P", -4, 9), mv("P", 9, 7)])

cases.case("closestlist", [
    "a = CircularArc((0, 0), (2, 0), (0, 2))",
    "s = CircularSector((5, 0), (7, 0), (5, 2))",
    "k = Curve(t, sin(t) + 4, t, -2, 2)",
    "U = (-6, 0)",
    "V = (-4, 2)",
    "W = (-2, 0)",
    "pl = PolyLine(U, V, W)",
    "L = {a, s, k, pl}",
    "P = (1, 1)",
    "Q = ClosestPoint(L, P)",
    "d = Distance(P, L)",
], [mv("P", 6, 1), mv("P", 0, 6), mv("P", -4, -1), mv("P", 3, -3)])

cases.case("closestlist", [
    "c = Circle((0, 0), 2)",
    "h = Hyperbola((-3, 0), (3, 0), 2)",
    "L = {c, {h, (9, 9)}}",
    "P = (5, 1)",
    "Q = ClosestPoint(L, P)",
    "d = Distance(P, L)",
], [mv("P", 1, 0.5), mv("P", 8, 8), mv("P", 0, 5)])

# The same curve on its own: `AlgoClosestPoint` keeps the parameter of its
# point between updates.
cases.case("closestlist", [
    "k = Curve(t, sin(t) + 4, t, -2, 2)",
    "P = (1, 1)",
    "Q = ClosestPoint(k, P)",
    "L = {k}",
    "R = ClosestPoint(L, P)",
], [mv("P", 6, 1), mv("P", 0, 6), mv("P", -4, -1), mv("P", 3, -3)])

# == pathlist

# `GeoList.pathChanged` and `pointChanged` with elements other than points.
cases.topic("pathlist")
cases.case("pathlist", [
    "c = Circle((0, 0), 2)",
    "f(x) = x + 5",
    "s = Segment((4, -1), (6, 1))",
    "L = {c, f, s}",
    "A = Point(L)",
    "p = PathParameter(A)",
], [mv("A", 5, 0.2), mv("A", -3, 2.5), mv("A", 1, 1)])

cases.case("pathlist", [
    "c = Circle((0, 0), 2)",
    "e = Ellipse((5, 0), (7, 0), 2)",
    "L = {c, e}",
    "u = 0.25",
    "A = Point(L, u)",
    "B = Point(L, 1.5)",
    "p = PathParameter(A)",
    "q = PathParameter(B)",
], [setn("u", 0.8), setn("u", 1.3), setn("u", 2.4)])

cases.case("pathlist", [
    "c = Circle((0, 0), 2)",
    "L = {{c, (5, 5)}, (9, 0)}",
    "u = 0.125",
    "A = Point(L, u)",
    "B = Point(L)",
    "p = PathParameter(A)",
    "q = PathParameter(B)",
], [setn("u", 0.25), mv("B", 5, 6), mv("B", 9, 1)])

# == closestparameter

cases.topic("closestparameter")
cases.case("closestparameter", [
    "A = (0, 0)",
    "B = (2, 1)",
    "C = (0, 3)",
    "D = (2, 5)",
    "g = Line(A, B)",
    "h = Line(C, D)",
    "P = Intersect(g, h)",
    "c = Circle(A, B)",
    "Q = ClosestPoint(c, P)",
    "a = PathParameter(Q)",
], [mv("D", 2, 4), mv("D", 2, 3), mv("D", 2, 4), mv("D", 0, 3), mv("D", 2, 5)])

cases.write()
