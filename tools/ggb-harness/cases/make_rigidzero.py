"""A rigid polygon with coincident first vertices."""

from caselib import Cases, mv

cases = Cases("rigidzero")
cases.case("points", [
    "A = (1, 2)",
    "B = (1, 2)",
    "C = (4, 5)",
    "D = (4, 2)",
    "M = Midpoint(C, D)",
    "p = RigidPolygon(A, B, C, D)",
], [mv("A", 0, 3), mv("B", 4, 3)])
cases.write()
