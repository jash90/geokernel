"""Partial derivatives outside the polynomial path."""

from caselib import Cases, setn

cases = Cases("partialnonpoly")

cases.case("nonpolynomial", [
    "a = 2", "n = 2", "f(x, y) = a sin(x) + x exp(y)",
    "g = NDerivative(f, x, n)", "h = NDerivative(f, y)",
    "p = g(1, 0)", "q = h(1, 0)",
], [setn("n", 1), setn("a", 3), setn("n", 0)])

cases.write()
