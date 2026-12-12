"""Five-point conics from constructed points."""

from caselib import Cases, mv

cases = Cases("conicincidence")
cases.case("parabola", [
    "p: (x + y)^2 = 4*(x - y)",
    "A = Point(p, 0.21)",
    "B = Point(p, 0.39)",
    "C = Point(p, 0.52)",
    "D = Point(p, 0.64)",
    "E = Point(p, 0.75)",
    "c = Conic(A, B, C, D, E)",
], [])
cases.case("scale", [
    "P = (0, 0)",
    "Q = (3, 3)",
    "l = Line(P, Q)",
    "m: y = 2",
    "A = Intersect(l, m)",
    "B = (1, 0)",
    "C = (0, 1)",
    "D = (4, 1)",
    "E = (0, -2)",
    "c = Conic(A, B, C, D, E)",
    "L = Coefficients(c)",
], [mv("Q", 3, 4), mv("Q", 3, 3)])
cases.write()
