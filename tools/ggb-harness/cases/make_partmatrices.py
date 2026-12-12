"""Images of conic parts and tangents that touch their limited paths."""

from caselib import Cases, mv

cases = Cases("partmatrices")

cases.case("ellipse", [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (0, 2)",
    "a = CircularArc(A, B, C)",
    "m = {{2, 0}, {0, 1}}",
    "b = ApplyMatrix(m, a)",
    "P = Point(b, 0.5)",
    "g = Line(A, B)",
    "h = Tangent(g, b)",
    "Q = (3, 3)",
    "j = Tangent(Q, b)",
], [mv("Q", 6, 6), mv("B", 3, 0)])

cases.case("homogeneous", [
    "k = Circle((0, 0), 2)",
    "s = Sector(k, 0, pi / 2)",
    "b = ApplyMatrix({{2, 0, 3}, {0, 1, -1}, {0, 0, 1}}, s)",
    "P = Point(b, 0.5)",
], [])

cases.write()
