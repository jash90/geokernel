"""Intersections with a segment, ray, arc or sector that lies outside it.

The property "Allow outlying intersections" (LimitedPath.allowOutlyingIntersections)
is off by default. Each case toggles it on an existing construction and moves the
free points so that the intersection enters or leaves the limited path.
"""

from caselib import Cases, mv, outlying

cases = Cases("outlying")

# A segment and a line crossing outside the segment.
cases.case("segment", [
    "A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)",
    "C = (6, -3)", "D = (6, 3)", "g = Line(C, D)", "P = Intersect(s, g)",
], [
    outlying("s", True), outlying("s", False), outlying("s", True),
    mv("B", 8, 0), outlying("s", False), mv("B", 2, 0), outlying("s", True),
    mv("A", 7, 0), outlying("s", False), outlying("s", True), mv("C", 6, -1),
])

# Both segments limit the intersection: the crossing lies on the second one only.
cases.case("segments", [
    "A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)",
    "C = (6, -1)", "D = (6, 3)", "t = Segment(C, D)", "P = Intersect(s, t)",
], [
    outlying("s", True), outlying("s", False), mv("C", 6, 1),
    outlying("s", True), outlying("t", True), outlying("s", False),
    outlying("s", True), outlying("t", False), outlying("t", True), outlying("s", False),
])

# A ray and a line crossing behind the ray's start, in both argument orders.
cases.case("ray", [
    "A = (0, 0)", "B = (4, 0)", "r = Ray(A, B)",
    "C = (-2, -3)", "D = (-2, 3)", "g = Line(C, D)",
    "P = Intersect(r, g)", "Q = Intersect(g, r)",
], [
    outlying("r", True), outlying("r", False), mv("A", -4, 0),
    outlying("r", True), outlying("r", False), mv("A", 0, 0), outlying("r", True),
])

# A quarter arc and a vertical line meeting its circle outside the arc.
cases.case("arc", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "k = CircularArc(O, A, B)",
    "C = (-3, -4)", "D = (-3, 4)", "g = Line(C, D)",
    "P = Intersect(k, g, 1)", "Q = Intersect(k, g, 2)",
], [
    outlying("k", True), outlying("k", False), outlying("k", True),
    mv("B", 0, -4), outlying("k", False), outlying("k", True), mv("C", 3, -4), mv("D", 3, 4),
])

# The unindexed command labels both outputs; one lies on the arc, the other not.
cases.case("arcline", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "k = CircularArc(O, A, B)",
    "E = (-5, -5)", "F = (5, 5)", "h = Line(E, F)", "R = Intersect(k, h)",
], [
    outlying("k", True), outlying("k", False), mv("A", 4, 1),
    outlying("k", True), outlying("k", False), mv("B", 0, -1), outlying("k", True),
])

# Two arcs of circles that cross once inside both and once outside both.
cases.case("arcs", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "k = CircularArc(O, A, B)",
    "U = (6, 0)", "V = (10, 0)", "W = (2, 0)", "l = CircularArc(U, V, W)",
    "P = Intersect(k, l)", "Q = Intersect(k, l, 1)", "S = Intersect(k, l, 2)",
], [
    outlying("k", True), outlying("l", True), outlying("k", False),
    outlying("k", True), outlying("l", False), mv("B", 0, -4),
    outlying("k", False), outlying("l", True), outlying("k", True),
])

# An arc and a circle, so that only one operand is limited.
cases.case("arccircle", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "k = CircularArc(O, A, B)",
    "M = (4, 4)", "R = (8, 4)", "c = Circle(M, R)", "P = Intersect(k, c)",
], [
    outlying("k", True), outlying("k", False), mv("M", 3, 3), outlying("k", True),
])

# A sector with a line outside it and a segment crossing it once.
cases.case("sector", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "s = CircularSector(O, A, B)",
    "C = (-3, -4)", "D = (-3, 4)", "g = Line(C, D)", "P = Intersect(g, s)",
    "E = (-5, 1)", "F = (6, 1)", "t = Segment(E, F)", "Q = Intersect(t, s)",
], [
    outlying("s", True), outlying("s", False), outlying("s", True),
    outlying("t", True), outlying("s", False), outlying("s", True), mv("E", 5, 1),
])

# A short segment and a circle: both indexed outputs and the unindexed pair.
cases.case("segmentcircle", [
    "A = (0, 0)", "B = (2, 0)", "s = Segment(A, B)",
    "M = (6, 0)", "R = (9, 0)", "k = Circle(M, R)",
    "P = Intersect(s, k, 1)", "Q = Intersect(s, k, 2)", "T = Intersect(s, k)",
], [
    outlying("s", True), outlying("s", False), mv("B", 10, 0),
    outlying("s", True), outlying("s", False), mv("A", 5, 0), outlying("s", True),
])

# A ray and a circle meeting the ray's line behind its start.
cases.case("raycircle", [
    "A = (0, 0)", "B = (4, 0)", "r = Ray(A, B)",
    "M = (-3, 0)", "R = (-1, 0)", "k = Circle(M, R)",
    "P = Intersect(k, r, 1)", "Q = Intersect(k, r, 2)", "T = Intersect(k, r)",
], [
    outlying("r", True), outlying("r", False), mv("A", -6, 0),
    outlying("r", True), outlying("r", False), mv("A", 0, 0), outlying("r", True),
])

# A tangent at a point of the arc's circle: the point starts on the arc and
# moves to the part of the circle outside it.
cases.case("tangent", [
    "O = (0, 0)", "A = (5, 0)", "B = (0, 5)", "k = CircularArc(O, A, B)",
    "T = (4, 3)", "t = Tangent(T, k)",
], [
    mv("T", -4, 3), outlying("k", True), outlying("k", False), mv("T", -3, -4),
    outlying("k", True), outlying("k", False), mv("T", 3, 4), outlying("k", True),
])

# A function graph and a parametric curve crossing a segment's extension.
cases.case("function", [
    "f(x) = x - 6", "A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)", "P = Intersect(f, s)",
], [
    outlying("s", True), outlying("s", False), mv("B", 8, 0), outlying("s", True),
])

cases.case("curve", [
    "c = Curve(t + 3, t - 3, t, -4, 4)", "A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)",
    "P = Intersect(c, s)",
], [
    outlying("s", True), outlying("s", False), mv("B", 8, 0), outlying("s", True),
])

# The Relation report of a segment and an oblique line crossing outside the segment.
cases.case("relation", [
    "A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)",
    "C = (6, -3)", "D = (8, 3)", "g = Line(C, D)", "t = Relation(s,g)",
], [
    outlying("s", True), outlying("s", False), mv("B", 8, 0), outlying("s", True),
])

# An arc and a polygon whose edges meet the arc's circle outside the arc.
cases.case("arcpolygon", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "k = CircularArc(O, A, B)",
    "E = (-4, -4)", "F = (-2, -4)", "G = (-2, -2)", "H = (-4, -2)", "p = Polygon(E, F, G, H)",
    "P = Intersect(k, p)",
], [
    outlying("k", True), outlying("k", False), mv("B", 0, -4), outlying("k", False),
])

# Common tangents of a half arc and a circle. The arc then turns so that the
# two labelled tangents touch its circle outside it.
cases.case("commontangent", [
    "O = (0, 0)", "A = (4, 0)", "B = (-4, 0)", "k = CircularArc(O, A, B)",
    "D = (6, 0)", "E = (7, 0)", "d = Circle(D, E)", "t = Tangent(k, d)",
], [
    {"action": "run", "line": "u = 1"},
    mv("A", 0, 4), outlying("k", True), outlying("k", False), mv("D", 8, 0),
    outlying("k", True), outlying("k", False), mv("A", 4, 0),
])
# The other two tangents get their labels on the way.
cases.cases[-1]["track_live_labels"] = True

# ClosestPoint of two segments is their line intersection.
cases.case("closest", [
    "A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)",
    "C = (6, -1)", "D = (6, 3)", "t = Segment(C, D)",
    "P = ClosestPoint(s, t)", "Q = ClosestPoint(t, s)",
], [
    outlying("s", True), outlying("s", False), mv("C", 6, 1),
    outlying("s", True), outlying("t", True), outlying("s", False),
])

# Undo, redo and a file round trip keep the value the construction had.
cases.case("history", [
    "O = (0, 0)", "A = (4, 0)", "B = (0, 4)", "k = CircularArc(O, A, B)",
    "C = (-3, -4)", "D = (-3, 4)", "g = Line(C, D)",
    "P = Intersect(k, g, 1)", "Q = Intersect(k, g, 2)",
], [
    outlying("k", True), {"action": "undo"}, {"action": "redo"},
    outlying("k", False), {"action": "undo"}, {"action": "reload_ggb"},
    mv("C", 3, -4), mv("D", 3, 4), outlying("k", False), {"action": "reload_ggb"},
    outlying("k", True), {"action": "reload"}, mv("B", 0, -4),
])

cases.write()
