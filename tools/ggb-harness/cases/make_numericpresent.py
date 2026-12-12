"""Restricted function names and list elements built by iterations."""

from caselib import Cases, mv, setn

cases = Cases("numericpresent")
cases.case("restriction", [
    "f(x) = x^2",
    "g = Function(f, (u+1), 0, 3)",
    "h = Function(f, u*(u+v), 0, 3)",
    "t = Text(g)", "s = Text(h)",
], [])
cases.case("iteration", [
    "A = (0, 0)", "B = (1, 0)", "s = Segment(A, B)", "n = 2",
    "L = {Iteration(Dilate(a, 2), a, {s}, n)}",
    "d = Element(L, 1)",
], [setn("n", 1), mv("B", 2, 0)])
cases.write()
