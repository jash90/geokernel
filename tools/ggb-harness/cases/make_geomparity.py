"""Geometry parity: the paths and regions of `Point`, `PointIn`,
`Distance` and `ClosestPoint`, and `AreCongruent` of conics.
"""

from caselib import Cases, mv, setn

cases = Cases("geomparity")

RELOAD = {"action": "reload_ggb"}

# == points on paths

cases.case("pathfunction", [
    "f(x) = x^2 / 4",
    "A = Point(f)",
    "a = 0.3",
    "B = Point(f, a)",
    "p = PathParameter(A)",
    "q = PathParameter(B)",
], [mv("A", 2, 5), setn("a", 0.8), mv("A", -3, 1), RELOAD])

cases.case("pathfunction", [
    "f(x) = sin(x) + 2",
    "A = Point(f, 0)",
    "B = Point(f, 1)",
    "C = Point(f, 0.5)",
], [RELOAD])

cases.case("pathlocus", [
    "A = (1, 1)",
    "B = Point(xAxis)",
    "L = Locus(Midpoint(A, B), B)",
    "P = Point(L)",
    "p = PathParameter(P)",
], [mv("P", 3, 3), mv("A", 2, 4), RELOAD])

# == distances and closest points

cases.case("distcurve", [
    "P = (1, 3)",
    "c = Curve(cos(t), sin(t), t, 0, 3)",
    "d = Distance(P, c)",
    "e = Distance(c, P)",
    "E = ClosestPoint(c, P)",
    "F = ClosestPoint(P, c)",
], [mv("P", -2, -1), mv("P", 0.5, 0.2)])

cases.case("distlocus", [
    "A = (1, 1)",
    "B = Point(xAxis)",
    "L = Locus(Midpoint(A, B), B)",
    "P = (3, 3)",
    "d = Distance(P, L)",
    "E = ClosestPoint(L, P)",
], [mv("P", -2, 4)])

cases.case("distvector", [
    "A = (0, 0)",
    "B = (2, 1)",
    "v = Vector(A, B)",
    "P = (3, 3)",
    "d = Distance(P, v)",
    "E = ClosestPoint(v, P)",
], [mv("P", -1, 2), mv("B", 4, -1)])

# == regions

cases.case("pointinequality", [
    "a(x, y) = x + y < 3",
    "A = PointIn(a)",
], [mv("A", 5, 5), mv("A", -1, 1), RELOAD])

cases.case("pointinequality", [
    "b(x, y) = y < x^2",
    "A = PointIn(b)",
], [mv("A", 2, 1), mv("A", 3, 10), RELOAD])

cases.case("pointinequality", [
    "g(x) = x > 1",
    "A = PointIn(g)",
], [mv("A", 0, 5), mv("A", 3, 1)])

# == congruence of conics

cases.case("congruentconics", [
    "F = (0, 1)",
    "d = Line((0, -1), (1, -1))",
    "G = (3, 4)",
    "h = Line((0, 2), (1, 2))",
    "p1 = Parabola(F, d)",
    "p2 = Parabola(G, h)",
    "b = AreCongruent(p1, p2)",
], [mv("G", 3, 5), mv("G", 1, 0)])

cases.case("congruentconics", [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (2, 3)",
    "D = (1, 1)",
    "E = (5, 1)",
    "F = (3, 4)",
    "e1 = Ellipse(A, B, C)",
    "e2 = Ellipse(D, E, F)",
    "b = AreCongruent(e1, e2)",
    "h1 = Hyperbola(A, B, (5, 0))",
    "h2 = Hyperbola(D, E, (6, 1))",
    "k = AreCongruent(h1, h2)",
], [mv("F", 3, 5), mv("F", 3, 4)])

# == more paths and regions

cases.case("pathlocus", [
    "A = (1, 1)",
    "k = Circle((0, 0), 2)",
    "B = Point(k)",
    "L = Locus(Midpoint(A, B), B)",
    "P = Point(L)",
    "p = PathParameter(P)",
    "d = Distance((3, 3), L)",
    "E = ClosestPoint(L, (-2, 1))",
], [mv("P", 1, 2), mv("A", 2, -1), mv("P", -1, 0), RELOAD])

cases.case("pathlocus", [
    "a = Slider(0, 3, 0.1)",
    "b = 1",
    "Q = (a, b a^2 / 4)",
    "L = Locus(Q, a)",
    "P = Point(L)",
    "p = PathParameter(P)",
], [mv("P", 2, 3), setn("b", 2), setn("b", 0.5)])

cases.case("pointinequality", [
    "c(x, y) = x^2 + y^2 ≤ 4",
    "A = PointIn(c)",
], [mv("A", 1, 1), mv("A", 5, 5), mv("A", -3, 0.5), RELOAD])

cases.case("pointinequality", [
    "d(x, y) = x > 0 ∧ y > 0",
    "A = PointIn(d)",
], [mv("A", 2, 3), mv("A", -1, 2), mv("A", -2, -3)])

cases.case("pointinequality", [
    "e(x, y) = y > sin(x)",
    "A = PointIn(e)",
], [mv("A", 1, 3), mv("A", 2, -1), RELOAD])

cases.case("pointinequality", [
    "h(y) = y < 2",
    "A = PointIn(h)",
], [mv("A", 1, 5), mv("A", 2, 1)])

cases.topic("pathlist")
cases.case("pathlist", [
    "A = (1, 2)",
    "B = (4, -1)",
    "C = (-2, 3)",
    "L = {A, B, C}",
    "P = Point(L)",
    "p = PathParameter(P)",
], [mv("P", 3.5, -0.5), mv("B", 5, 1), mv("P", -1, 2.5), mv("C", -3, 4)])

cases.case("pathlist", [
    "A = (1, 2)",
    "B = (4, -1)",
    "C = (-2, 3)",
    "k = Slider(0, 1, 0.05)",
    "P = Point({A, B, C}, k)",
    "p = PathParameter(P)",
], [setn("k", 0.3), setn("k", 0.6), setn("k", 0.95), mv("C", 0, 0), RELOAD])

cases.case("pathlist", [
    "A = (1, 2)",
    "B = (4, -1)",
    "L = {A, 7, B}",
    "P = Point(L)",
    "Q = Point(L, 0.4)",
    "p = PathParameter(P)",
    "q = PathParameter(Q)",
], [mv("P", 3, 0), mv("A", 2, 2), mv("B", 1, 1)])

cases.case("pathlist", [
    "a = 1",
    "A = (1, 2)",
    "B = (sqrt(a), -1)",
    "L = {A, B}",
    "P = Point(L)",
    "p = PathParameter(P)",
    "D = Point({(5, 5), (-5, 5), (0, -6)})",
], [mv("P", 1, 1.5), setn("a", -1), setn("a", 4), mv("D", -4, 4)])

cases.case("pathlist", [
    "A = (1, 2)",
    "B = (4, -1)",
    "C = (-2, 3)",
    "L = {A, B, C}",
    "P = Point(L)",
], [mv("P", 3.5, -0.5), mv("P", -1, 2.5), RELOAD])

cases.write()
