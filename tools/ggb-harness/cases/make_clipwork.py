"""A polygon overlay whose long collinear side is simplified before the sweep."""

from caselib import Cases

cases = Cases("clipwork")
cases.case("collinear", [
    "p = Polygon(Sequence((j, If(j < 9999, 0, 3)), j, 0, 9999))",
    "q = Polygon((9997, -1), (10001, -1), (10001, 4), (9997, 4))",
    "u = IntersectPath(p, q)",
], [])
cases.write()
