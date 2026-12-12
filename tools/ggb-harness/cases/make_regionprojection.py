"""Region membership in the algebra input."""

from caselib import Cases, mv, setn

cases = Cases("regionprojection")

cases.case("circle", [
    "A = (0, 0)",
    "r = 2",
    "c = Circle(A, r)",
    "P = (1, 0)",
    "b = IsInRegion(P, c)",
], [mv("P", 4, 3), mv("A", 3, 3), setn("r", -1), setn("r", 1)])

cases.case("polygon", [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (0, 4)",
    "q = Polygon({A, B, C})",
    "P = (5, 1)",
    "b = IsInRegion(P, q)",
], [mv("P", 1, 1), mv("C", 0, 0), mv("C", 0, 4)])

cases.case("inequality", [
    "P = (1, 1)",
    "r: x + y >= 0",
    "b = IsInRegion(P, r)",
], [mv("P", -3, 1), mv("P", 3, -1)])

cases.case("inline", [
    "b = IsInRegion((3, 0), Circle((0, 0), 2))",
], [])

cases.write()
