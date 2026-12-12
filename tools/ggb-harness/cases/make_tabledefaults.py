"""Record default foreground colours of named TableText cells."""

from caselib import Cases, mv

cases = Cases("tabledefaults")

cases.case("points", [
    "A = (0, 0)",
    "B = (4, 0)",
    "M = Midpoint(A, B)",
    "s = Segment(A, B)",
    "P = Point(s, 0.25)",
    "table = TableText({{A, M, P}})",
], [mv("B", 8, 0)])

cases.case("scalars", [
    "a = 3",
    "q = true",
    "α = 45°",
    "table = TableText({{a, q, α}})",
], [])

cases.case("shapes", [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (0, 4)",
    "p = Polygon(A, B, C)",
    "l = {1, 2}",
    "table = TableText({{p, l}})",
], [])

cases.case("functions", [
    "f(x) = x^2",
    "g(x) = x < 2",
    "table = TableText({{f, g}})",
], [])

cases.write()
