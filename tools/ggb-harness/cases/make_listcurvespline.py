"""Printed coordinates of transformed splines and curve derivatives."""

from caselib import Cases, mv

cases = Cases("listcurvespline")

cases.case("spline", [
    "A = (0, 0)", "B = (1, 2)", "C = (2, 0)",
    "s = Spline({A, B, C})",
    "p = Dilate(s, 2, (0, 0))",
    "L = Translate({s}, Vector((1, 2)))",
    "q = Element(L, 1)",
    "textP = Text(p)", "textQ = Text(q)",
], [mv("B", 1, 1)])

cases.case("derivative", [
    "c = Curve(t^2, t^3, t, 0, 3)",
    "d = Derivative(c)",
    "m = {{0, 1}, {1, 0}}",
    "p = ApplyMatrix(m, d)",
    "textP = Text(p)",
], [])

cases.write()
