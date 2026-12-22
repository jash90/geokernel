"""Polygon angles acquire output slots as the regular polygon grows."""

from caselib import Cases, setn

cases = Cases("polygonangles")
cases.case("growth", [
    "A = (0, 0)",
    "B = (3, 0)",
    "n = 3",
    "p = Polygon(A, B, n)",
    "w = InteriorAngles(p)",
    "u = Angle(p)",
], [
    setn("n", 5),
    {"action": "add", "line": "readAngleFour = w_{4} + 0 n"},
    {"action": "add", "line": "readAngleFive = u_{5} + 0 n"},
    setn("n", 3),
    setn("n", 4),
])
cases.write()
