"""Conics selected by list indexing."""

from caselib import Cases, setn

cases = Cases("listconics")
cases.case("mixed", [
    "n = 1",
    "c = Circle((1, 2), 3)",
    "e = Ellipse((-2, 0), (2, 0), 3)",
    "l = {c, e}",
    "p = l(n)",
], [setn("n", 2), setn("n", -2), {"action": "reload"}])
cases.case("specific", [
    "n = 1",
    "c = Circle((0, 0), 1)",
    "e: 4x^2 + 9y^2 = 36",
    "l = {e, c}",
    "p = l(n)",
    "A = Center(p)",
], [setn("n", 2), setn("n", 3), setn("n", 1), {"action": "reload"}])
cases.case("anonymous", [
    "l = Sequence(Circle((1, 2), k), k, 1, 3)",
    "p = l(2)",
], [])
cases.write()
