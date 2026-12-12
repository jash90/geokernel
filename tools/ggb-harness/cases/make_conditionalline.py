"""A line and a conic selected by AlgoIf in both argument orders."""

from caselib import Cases, setn

cases = Cases("conditionalline")
cases.case("types", [
    "n = 1",
    "l: 2x - 3y = 6",
    "e: x^2 + 4y^2 = 4",
    "A = (0, -2)",
    "B = (3, 0)",
    "g = If(n > 0, Line(A, B), e)",
    "h = If(n > 0, e, l)",
    "q = If(n > 0, Line(A, B), n < 0, e)",
    "P = Point(g, 0.75)",
    "t = Type(g)",
    "s = Type(h)",
    "u = Type(q)",
    "v = Coefficients(g)",
    "d = Distance((0, 0), g)",
    "R = Intersect(g, xAxis, 1)",
], [setn("n", -1), setn("n", 0), setn("n", 1)])
cases.write()
