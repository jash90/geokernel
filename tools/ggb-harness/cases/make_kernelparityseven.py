"""Kernel parity 7: `list(n)` of conics and lines, free `t` in `Sum` and
`Product`, `Extremum` through `ExtremumFinder`, exact `nCr` and `nPr`, and
`Iteration` and `IterationList` over objects.
"""

from caselib import Cases, setn

cases = Cases("kernelparityseven")

# == elementcalls
# `l(n)` reads its index as `handleElementOf` does: rounded, and a negative
# one counts from the end. Of a list of conics it is an equation
# (`AlgoDependentImplicitPoly`), which stays a conic while the index is in
# range; of lines, segments and rays a copy of the element. Past the end
# the reference replaces such a conic by an implicit curve, which the
# harness cannot follow, so the conic steps stay in range.
cases.case("elementcalls", [
    "A = (1, 2)",
    "n = 1",
    "h = Line(A, (0, 0))",
    "k = Line(A, (3, 0))",
    "s = Segment(A, (5, 5))",
    "m = {h, k}",
    "g = m(n)",
    "q = {s, s}",
    "p = q(n)",
], [setn("n", 2), setn("n", 3), setn("n", -1), setn("n", 1), {"action": "reload"}])

cases.case("elementcalls", [
    "A = (1, 2)",
    "n = 1",
    "c = Circle(A, 1)",
    "d = Circle(A, 2)",
    "f = Circle((0, 0), 3)",
    "l = {c, d, f}",
    "r = l(n)",
    "e = Ellipse(A, (4, 0), 5)",
    "h = Hyperbola(A, (4, 0), 1)",
    "b = Ellipse((0, 0), (2, 1), 3)",
    "k = {e, h, b}",
    "s = k(n)",
], [setn("n", 2), setn("n", -1), setn("n", -3), setn("n", 1.6), setn("n", -2.4), setn("n", 3)])

cases.case("elementcalls", [
    "A = (1, 2)",
    "n = 2",
    "u = Ray(A, (0, 0))",
    "v = Ray((0, 0), A)",
    "w = {u, v}",
    "t = w(n)",
], [setn("n", -2), setn("n", 0.6), setn("n", 1.4), setn("n", 3), setn("n", -1)])

# == sumfree
# A free `t` makes the fold a function of `t` (`ParametricProcessor`).
cases.case("sumfree", [
    "n = 3",
    "g = Sum(k t^2 + 1, k, 1, n)",
    "a = g(2)",
    "p = Product(t - k, k, 1, n)",
    "c = p(5)",
    "u = Sum(t / k - 1, k, 1, n)",
    "d = u(6)",
], [setn("n", 4), setn("n", 1), setn("n", 0)])

cases.case("sumfree", [
    "n = 2",
    "g = Sum(sqrt(k + t), k, 1, n)",
    "a = g(1)",
    "h = Product(abs(t) + k, k, 1, n)",
    "b = h(-2)",
    "f = Sum(t^k, k, 1, n)",
    "w = f(x)",
], [setn("n", 3), setn("n", 5)])

# == extremum
cases.case("extremum", [
    "f(x) = x^4 - 3x^2 + x",
    "a = -3",
    "b = 0",
    "M = Extremum(f, a, b)",
    "N = Extremum(f, 0, 3)",
    "g(x) = sin(3x) / (1 + x^2)",
    "P = Extremum(g, -1, 1)",
    "Q = Extremum(g, 0.2, 2)",
    "h(x) = abs(x - 0.3) + 0.1x",
    "R = Extremum(h, -2, 2)",
    "k(x) = exp(-x^2) cos(5x)",
    "S = Extremum(k, -0.5, 0.5)",
    "T = Extremum(k, 0.3, 1)",
], [setn("a", -2.5), setn("a", -1), setn("b", 2)])

cases.case("extremum", [
    "f(x) = x^5 - 4x^3 + 2x - 1",
    "L = Extremum(f, -3, 3)",
    "g(x) = sin(x) + sin(2.3x) / 2",
    "K = Extremum(g, -6, 6)",
    "h(x) = x^3 / (x^2 + 1) - x / 3",
    "J = Extremum(h, -4, 4)",
], [])

# == ncr
cases.case("ncr", [
    "a = nCr(200, 100)",
    "b = nCr(1000, 3)",
    "c = nPr(300, 150)",
    "d = nCr(130, 65)",
    "e = nPr(60, 30)",
    "n = 140",
    "f = nCr(n, 70)",
    "g = nPr(n, 40)",
    "h = nCr(1030, 500)",
    "j = nPr(170, 170)",
], [setn("n", 300), setn("n", 1029), setn("n", 2000)])

# == iterationobjects
# Local variables of any class (`AlgoIterationList`, `AlgoIteration`): a
# command of them is a walk. `Iteration` starts its variables from the last
# seeds, `IterationList` from the first ones.
cases.case("iterationobjects", [
    "L = IterationList(Rotate(a, 30°), a, {(1, 0)}, 4)",
    "M = Iteration(Midpoint(a, (0, 0)), a, {(4, 4)}, 3)",
    "Q = IterationList(a + (1, 2), a, {Vector((1, 1))}, 3)",
    "S = Iteration(a + b, a, b, {(1, 0), (0, 1)}, 3)",
    "A = (2, 1)",
    "n = 3",
    "T = IterationList(Rotate(a, 90°, A), a, {(4, 1)}, n)",
    "U = Iteration(Midpoint(a, b), a, b, {A, (0, 0), (6, 3)}, n)",
    "V = IterationList(Midpoint(a, b), a, b, {A, (0, 0), (6, 3)}, n)",
], [setn("n", 1), setn("n", 0), setn("n", 5), {"action": "move", "label": "A", "x": -1.0, "y": 2.0}, setn("n", -1)])

cases.write()
