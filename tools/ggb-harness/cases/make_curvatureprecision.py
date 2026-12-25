"""Scalar curvature at a known parameter of a parametric curve."""

from caselib import Cases, setn

cases = Cases("curvatureprecision")
cases.case("curve", [
    "c = Curve(t^2, (t^2 - 1) (t^2 - t + 2), t, -2, 2)",
    "n = -1",
    "P = c(n)",
    "k = Curvature(P, c)",
], [setn("n", 1), setn("n", 0.75)])
for body in ("cosh(x)", "sec(x)", "3cosh(x / 3)"):
    cases.case("hyperbolic", [
        f"f(x) = {body}",
        "n = 1",
        "P = (n, f(n))",
        "k = Curvature(P, f)",
    ], [setn("n", -1), setn("n", 0.25)])

cases.write()
