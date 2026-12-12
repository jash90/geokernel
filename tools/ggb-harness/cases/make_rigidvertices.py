"""Rigid polygons made from dependent vertices with existing readers."""

from caselib import Cases, mv, setn
from scriptlib import look


cases = Cases("rigidvertices")
cases.case("dependent", [
    "S = (8, 0)",
    "B = Midpoint(S, (0, 0))",
    "A = (0, 0)",
    "C = B + (-3, 2)",
    "M = Midpoint(B, C)",
    "r = y(C)",
    "w = x(C)",
    "h = y(B)",
    "d = Distance(A, C)",
    "N = C + (0, 0)",
    "p = RigidPolygon(A, B, C)",
], [look("B", "visible"), look("C", "visible"),
    mv("S", 12, 0), mv("B", 0, 4), mv("A", 1, 0)])

for pivot, sibling in [("I_{1}", "I_{2}"), ("I_{2}", "I_{1}")]:
    for read_pivot in [False, True]:
        cases.case("siblings", [
            "A = (0, 0)",
            "B = (0, 3)",
            "C = (3, 0)",
            "r = 2",
            "g = Line(A, C)",
            "c = Circle(A, r)",
            "I = Intersect(g, c)",
            f"D = {sibling} + (0, 1)",
        ] + ([f"E = {pivot} + (0, 1)"] if read_pivot else []) + [
            f"p = RigidPolygon(A, {pivot}, B)",
        ], [mv(pivot, 0, 2), setn("r", 5), mv("A", 1, 0)])
        cases.cases[-1]["observe"] = ["A", "B", "C", "r", "g", "c", pivot, "p"]
        if read_pivot:
            cases.cases[-1]["observe"].append("E")
cases.case("segment", [
    "A = (0, 0)", "B = (0, 3)",
    "s = Segment(A, 2)",
    "p = RigidPolygon(A, C, B)",
], [mv("A", 1, 0)])
cases.cases[-1]["observe"] = ["A", "B", "C", "s", "p"]
cases.write()
