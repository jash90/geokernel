"""Inverse hyperbolic domains and intermediate overflow."""

from caselib import Cases, setn

cases = Cases("inversehyperbolic")

cases.case("domain", [
    "a = 1", "b = -1",
    "h = acosh(a)", "s = asinh(a)", "t = atanh(a)",
    "u = asinh(b)", "v = atanh(b)",
], [setn("a", 0.1), setn("a", 1e160), setn("b", -1e160), setn("b", -0.02)])

cases.write()
