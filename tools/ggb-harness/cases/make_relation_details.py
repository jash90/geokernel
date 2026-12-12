"""Symbolic tangency checks used by Relation."""

from caselib import Cases

cases = Cases("relationdetails")
cases.case("circle", [
    "A = (0, 0)",
    "B = (4, 0)",
    "H = (5, 0)",
    "c = Circle(A, B)",
    "t = Tangent(H, c)",
    "b = IsTangent(t_{1}, c)",
    "q = ProveDetails(b, true)",
], [])
cases.write()
