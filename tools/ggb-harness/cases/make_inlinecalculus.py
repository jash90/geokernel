"""Calculus commands with the function written in place: the command
processor evaluates every argument (`CommandProcessor.resArgs`), so the
numbers resolve as they do after a named function.
"""

from caselib import Cases, setn

cases = Cases("inlinecalculus")

cases.case("sums", [
    "n = 42",
    "a = LeftSum(sin(x), 4, 13, n)",
    "b = LowerSum(sin(x), 4, 13, n)",
    "c = UpperSum(sin(x), 4, 13, n)",
    "d = TrapezoidalSum(sin(x), 4, 13, n)",
    "e = RectangleSum(sin(x), 4, 13, n, 0.05)",
    "s(x) = sin(x)",
    "p = LowerSum(s, 4, 13, n)",
    "q = UpperSum(s, 4, 13, n)",
], [setn("n", 7), setn("n", 100)])

cases.case("integrals", [
    "n = 1",
    "a = NIntegral(x^2, -1, n)",
    "b = Integral(x^3, 0, n)",
    "c = Integral(If(x > 2, 1, 2), 0, n)",
    "d = Integral(If(x^2 > 1, 1, x > 7, 0, 0), -2, n)",
    "e = IntegralBetween(sin(x), cos(x), 0, n)",
    "f = Integral(x^2, x + 1, 0, n)",
    "g = Integral(x^2, 0, n, false)",
], [setn("n", 2.5), setn("n", -1)])

cases.case("inflection", [
    "P = InflectionPoint(x^3 - 3x^2)",
], [])

cases.write()
