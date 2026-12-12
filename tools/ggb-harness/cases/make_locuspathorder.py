"""Records list path parameters after Locus orders and orients a loop."""

from caselib import Cases, mv, setn


cases = Cases("locuspathorder")
cases.case("segments", [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (4, 3)",
    "D = (0, 3)",
    "a = Segment(A, B)",
    "b = Segment(C, B)",
    "c = Segment(C, D)",
    "d = Segment(D, A)",
    "s = {a, d, b, c}",
    "P = Point(s)",
    "Q = P + (1, 1)",
    "L = Locus(Q, P)",
    "u = 0.375",
    "R = Point(s, u)",
    "v = PathParameter(P)",
], [setn("u", 0.625), mv("P", 4, 1), mv("C", 5, 3)])
cases.case("arcs", [
    "A = (0, 0)",
    "B = (4, 0)",
    "a = Segment(A, B)",
    "b = Semicircle(A, B)",
    "s = {a, b}",
    "P = Point(s)",
    "Q = P + (1, 1)",
    "L = Locus(Q, P)",
    "u = 0.625",
    "R = Point(s, u)",
    "v = PathParameter(P)",
], [setn("u", 0.875), mv("B", 3, 0)])
cases.case("driver", [
    "A = (1, 3)",
    "B = (4, 3)",
    "C = (4, -3)",
    "D = (1, -3)",
    "a = Segment(A, B)",
    "b = Segment(C, B)",
    "c = Segment(C, D)",
    "d = Segment(D, A)",
    "s = {a, d, b, c}",
    "P = Point(s)",
    "Q = P + (1, 1)",
    "L = Locus(Q, P)",
    "v = PathParameter(P)",
], [mv("B", 5, 3)])
cases.write()
