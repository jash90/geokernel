"""Path parameters of points projected onto implicit curves."""

from caselib import Cases, mv, setn


cases = Cases("implicitparameters")
cases.case("quartic", [
    "c: x^4 + 2x^2 y^2 - 4x^2 + 3.6x + y^4 - 4y^2 = 0.81",
    "P = Point(c)",
    "p = PathParameter(P)",
    "u = 0.3",
    "Q = Point(c, u)",
    "q = PathParameter(Q)",
], [mv("P", 0.5, 0.3), mv("P", -1.5, 1.2), mv("P", 0.6, -0.4),
    mv("P", -2, -2), setn("u", 0.8), setn("u", 0.05)])
cases.case("cubic", [
    "c: y^2 = x^3 - x + 1",
    "P = Point(c)",
    "p = PathParameter(P)",
], [mv("P", 1, 2), mv("P", -1, 0.5), mv("P", 3, -5)])
cases.write()
