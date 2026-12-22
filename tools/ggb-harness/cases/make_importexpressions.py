"""Saved expression operations also accepted by the algebra input."""

from caselib import Cases, setn

cases = Cases("importexpressions")

cases.case("matrix", [
    "n = 2",
    "m = {{1, 3}, {0, 1}}",
    "p = {{2, 1}} * m^n",
    "q = m^(-1)",
    "r = m^0",
    "s = m * {{1}, {2}, {3}}",
], [setn("n", 3)])

cases.case("constantintersection", [
    "f(x) = x^2",
    "h = 9",
    "A = Intersect(f, h, 1)",
    "B = Intersect(f, h, 2)",
    "L = {Intersect(f, 4)}",
], [setn("h", 16)])

cases.write()
