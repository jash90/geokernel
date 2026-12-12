"""Compound paths containing copies of polygons and functions."""

from caselib import Cases, mv

cases = Cases("listpathcopies")

cases.case("polygon", [
    "A = (0, 0)",
    "p = Polygon(A, (4, 0), (0, 4))",
    "polygons = Sequence(p, j, 1, 1)",
    "P = Point(polygons, 0.125)",
    "B = (2, -1)",
    "Q = ClosestPoint(polygons, B)",
    "d = Distance(B, polygons)",
], [mv("B", 2, 1), mv("A", 0, -2)])

cases.case("graph", [
    "f(x) = x",
    "graphs = Sequence(f, j, 1, 1)",
    "R = Point(graphs, 0.5)",
    "B = (2, 0)",
    "S = ClosestPoint(graphs, B)",
], [mv("B", 0, 4)])

cases.write()
