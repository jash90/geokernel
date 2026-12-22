"""Dependent function derivatives and geometry after numeric updates."""

from caselib import Cases, setn

cases = Cases("valueupdates")

cases.case("prime", [
    "a = 3",
    "f(x) = If(x >= 0, a sin(x))",
    "f'(x) = f'(x)",
    "f''(x) = f''(x)",
    "A = (0, f'(0))",
    "B = (0, f''(0))",
], [setn("a", 5)])

cases.case("tangent", [
    "a = 3",
    "f(x) = x tan(30°) - x^2 / (a cos(30°))^2",
    "v = (0, 2)",
    "g = Translate(f, v)",
    "s = Function(g, 0, 4)",
    "A = (2, s(2))",
    "t = Tangent(A, s)",
], [setn("a", 5)])

cases.case("shortray", [
    "a = 1",
    "A = (0, 0)",
    "B = (a, a)",
    "r = Ray(A, B)",
    "g: x = 2",
    "C = Intersect(r, g)",
], [setn("a", 10 ** -9), setn("a", -10 ** -9), setn("a", 1)])

cases.case("seed", [
    "a = 8",
    "f(x) = x (a - x)",
    "s = Segment((0, 0), (12, 0))",
    "A = Intersect(f, s, (7, 0))",
], [setn("a", 3), setn("a", -2), setn("a", 8)])

cases.case("sumscale", [
    "a = 1",
    "f(x) = a sin(137 x) + cos(97 x)",
    "s = LowerSum(f, -1, 3, 5)",
], [setn("a", 2)])
cases.cases[-1]["view"] = [-5, 5, -4, 4, 80, 75]

cases.write()
