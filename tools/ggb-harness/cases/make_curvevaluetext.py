"""Value and formula text of Cartesian curves with changing coefficients."""

from caselib import Cases, setn

cases = Cases("curvevaluetext")
cases.case("coefficients", [
    "a = 3",
    "c = Curve(a * t, -7 * t^3 + 4 * t^2, t, 0, 3)",
    "plain = Text(c)",
    "formula = FormulaText(c)",
    "symbolic = FormulaText(c, false)",
], [setn("a", 1), setn("a", -1), setn("a", 0)])
cases.write()
