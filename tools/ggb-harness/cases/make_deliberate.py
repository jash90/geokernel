"""Deliberate differences: the rows of DIFFERENCES.md that once were kept on
purpose and now follow the reference. Each topic is a small construction
typed from scratch.
"""

from caselib import Cases, mv, setn

cases = Cases("deliberate")

# == closestlines

# `ClosestPoint` of two segments or rays is `AlgoClosestPointLines`: the
# intersection of the lines, wherever it lies.
cases.case("closestlines", [
    "A = (0, 0)",
    "B = (1, 0)",
    "C = (3, 1)",
    "D = (3, 2)",
    "s = Segment(A, B)",
    "t = Segment(C, D)",
    "P = ClosestPoint(s, t)",
    "r = Ray(C, D)",
    "Q = ClosestPoint(s, r)",
    "g = Line(A, C)",
    "R = ClosestPoint(g, t)",
], [mv("D", 4, 2), mv("C", 1, 1), mv("D", 1, 3)])

# == infinitypolyline

# A polyline through a point at infinity: its length is not finite.
cases.case("infinitypolyline", [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (0, 1)",
    "D = (2, 1)",
    "g = Line(A, B)",
    "h = Line(C, D)",
    "P = Intersect(g, h)",
    "p = PolyLine(A, P, C)",
    "q = PolyLine(A, B, C)",
], [mv("D", 2, 2), mv("D", 2, 1)])

# == crosslists

# `⊗` of two lists is the cross product of the two triples
# (`MyList.vectorProduct`).
cases.case("crosslists", [
    "a = {1, 2, 3} ⊗ {4, 5, 6}",
    "b = {1, 2} ⊗ {3, 4}",
], [])

# == transformedsides

# `Transform.transformPoly` gives each side of the image the
# "Allow outlying intersections" flag of the side it is the image of.
cases.case("transformedsides", [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (0, 2)",
    "p = Polygon(A, B, C)",
    "u = Vector((1, 1))",
    "g = Line((5, -3), (5, 3))",
], [
    {"action": "outlying_intersections", "label": "c", "allowed": True},
    {"action": "add", "line": "q = Translate(p, u)"},
    {"action": "add", "line": "I = Intersect(c', g)"},
    {"action": "add", "line": "J = Intersect(a', g)"},
    mv("B", 3, 0),
])

# == reservedlabels

# `inf`, `Infinity`, `NaN` and `Undefined` are constants, not labels: a line
# that assigns to one is an equation without variables, an undefined line.
cases.case("reservedlabels", [
    "e: inf = 3",
    "f: NaN = 3",
    "g: Undefined = 3",
    "h: Infinity = 2",
    "k: infinity = 1",
], [])

cases.write()
