"""Transformed functions and curves used by geometry commands."""

from caselib import Cases, mv, setn


cases = Cases("transformedpaths")
cases.case("listcurve", [
    "c = Curve(t, 0, t, -2, 2)",
    "A = (1, 3)",
    "u = Vector(A)",
    "L = Translate({c}, u)",
    "B = (1, 5)",
    "C = ClosestPoint(L, B)",
    "d = Distance(B, L)",
    "P = Point(L)",
    "p = PathParameter(P)",
    "k = 0.75",
    "Q = Point(L, k)",
], [mv("P", 0, 4), mv("B", 9, 3), mv("A", 0, 2), setn("k", 0.25)])
cases.case("translatefunction", [
    "k = 1",
    "f(x) = If(0 < x < k, 2 + x, 1 < x < 2, -1)",
    "A = (4, 0)",
    "u = Vector(A)",
    "g(x) = Translate(f, u)",
    "v = g(4.5)",
], [mv("A", 3, 0), mv("A", 4, 2), setn("k", 0.25)])
cases.case("rigidorder", [
    "C = (1, 2)",
    "B = (4, 0)",
    "A = (0, 0)",
    "p = RigidPolygon(A, B, C)",
    "xC = x(C)",
], [mv("B", 0, 4), mv("A", 1, 0)])
cases.write()
