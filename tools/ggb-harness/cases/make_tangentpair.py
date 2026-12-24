#!/usr/bin/env python3
"""Writes cases/tangentpair.json: which of two tangents is the first one.

A file opened without tangent points starts without an order of the two
tangents. The first update that finds two points takes the natural one, and
the next update fixes it. `R` and `S` show the order.

New cases go at the end of their topic and new topics at the end of the file,
so that existing ids keep their meaning.
"""

from caselib import Cases, mv, num, pt, setn

cases = Cases("tangentpair")
case = cases.case
reload = {"action": "reload_ggb"}


def pair(*tangent):
    return ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, 1)", *tangent, pt("Q", 2, 1),
            "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"]


# P is in the circle when the file is opened
through = pair("P = (a + 2, 0.5)", "g = Tangent(P, c)")
# P moves to the right, where the pair gets its first two points, and across
# to the left: the two points change places
case("point", through, [setn("a", -2), reload, setn("a", 0), setn("a", -4)])
# the circle leaves P in small steps
case("point", through, [setn("a", -2), reload] + [mv("O", 0, y / 5) for y in range(1, 12)])

# tangents parallel to a line that is undefined when the file is opened
along = pair("l = Line(O, (a, 3 sqrt(n)))", "g = Tangent(l, c)")
case("line", [num("n", 1)] + along, [setn("a", 4), setn("n", -1), reload, setn("n", 1), setn("a", -4)])
cases.write()
