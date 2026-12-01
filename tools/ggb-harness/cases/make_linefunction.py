#!/usr/bin/env python3
"""Writes cases/linefunction.json: a function as the direction of a line.

`Line(A, f)` and `PerpendicularLine(A, f)` take a function (`Lineable2D`):
its slope when it is a polynomial of degree one, else no direction, so the
line is undefined. The steps move the point and drive the slope through 0.
"""

from caselib import Cases, mv, num, pt, setn

cases = Cases("linefunction")
case = cases.case
topic = cases.topic

topic("linear")
for a, b in [(2, 1), (-0.5, 3), (1, 0)]:
    case(
        "linear",
        [pt("A", 1, 2), num("a", a), num("b", b), "f(x) = a x + b",
         "g = Line(A, f)", "h = PerpendicularLine(A, f)"],
        [mv("A", -3, 0.5), setn("a", 0), setn("a", -3), setn("b", 2)],
    )
case(
    "linear",
    [pt("A", 2, -1), "f(x) = 3 (x - 1) + x", "g = Line(A, f)", "h = PerpendicularLine(A, f)"],
    [mv("A", 0, 0)],
)

topic("other")
for definition in ["f(x) = x^2", "f(x) = 3", "f(x) = sin(x)", "f(x) = x^2 - x^2 + 2x"]:
    case(
        "other",
        [pt("A", 1, 2), definition, "g = Line(A, f)", "h = PerpendicularLine(A, f)"],
        [mv("A", 4, -1)],
    )

cases.write()
