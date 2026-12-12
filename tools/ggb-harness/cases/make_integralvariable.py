"""Variable names supplied to the one-variable integral commands."""

from caselib import Cases

cases = Cases("integralvariable")
cases.case("named", [
    "f(x) = x^2",
    "a = 3",
    "g = Integral(f, a)",
    "h = IntegralBetween(f, a)",
    "k = NIntegral(f, a)",
    "q = Integral(f, t)",
    "m = g(2)",
    "n = h(2)",
    "p = k(2)",
], [])
cases.write()
