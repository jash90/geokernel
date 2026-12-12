"""Prove membership of a point in a conic given by five points."""

from caselib import Cases

cases = Cases("shellconicrelation")
for name, points in [
    ("ellipse", ["(4, 0)", "(0, 3)", "(-4, 0)", "(0, -3)", "(2.4, 2.4)"]),
    ("parabola", ["(0, 0)", "(1, 1)", "(-1, 1)", "(2, 4)", "(-2, 4)"]),
    ("circle", ["(4, 0)", "(0, 4)", "(-4, 0)", "(0, -4)", "(2.4, 3.2)"]),
]:
    script = [f"{label} = {point}" for label, point in zip("ABCDE", points)]
    cases.case(name, script + [
        "c = Conic(A, B, C, D, E)",
        "P = Point(c)",
        "founder = ProveDetails(A ∈ c, true)",
        "member = ProveDetails(P ∈ c, true)",
    ], [])
cases.write()
