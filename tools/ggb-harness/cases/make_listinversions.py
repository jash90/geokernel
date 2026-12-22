"""Inversions of conic entries in a list."""

from caselib import Cases, mv, setn

cases = Cases("listinversions")
cases.case("conics", [
    "A = (-1, 0)",
    "B = (1, 0)",
    "O = (0, 0)",
    "n = 2",
    "e = Ellipse(A, B, 3)",
    "h = Hyperbola(A, B, 0.5)",
    "line = Line((0, -1), (2, -1))",
    "p = Parabola(B, line)",
    "k = Circle(O, n)",
    "L = {e, h, p}",
    "T = Mirror(L, k)",
    "U = Mirror(L, e)",
], [setn("n", 1), mv("O", 1, 2)])
cases.write()
