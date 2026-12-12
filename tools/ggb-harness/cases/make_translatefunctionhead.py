"""Translate a piecewise function with an explicit function output label."""

from caselib import Cases, mv, pt, setn

cases = Cases("translatefunctionhead")
cases.case("piecewise", [
    "k = 1",
    "f(x) = If(0 < x < k, 2 + x, 1 < x < 2, -1)",
    pt("A", 4, 0),
    "u = Vector((0, 0), A)",
    "g(x) = Translate(f, u)",
    "a = g(4.5)",
    "b = g(5.5)",
    "s = Text(g)",
], [setn("k", 2), mv("A", 3, 2), setn("k", 1)])
cases.write()
