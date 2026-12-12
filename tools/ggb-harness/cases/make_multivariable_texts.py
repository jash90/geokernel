"""Text and formula labels made from a function of two variables."""

from caselib import Cases, setn

cases = Cases("multivariabletext")
cases.case("value", [
    "a = 1",
    "g(u, v) = a u v",
    "t = Text(g)",
    "p = FormulaText(g)",
    "q = FormulaText(g, true, true)",
], [setn("a", 2)])
cases.write()
