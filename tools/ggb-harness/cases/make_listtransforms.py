#!/usr/bin/env python3
"""Transformations of lists: `Translate`, `Rotate`, `Mirror`/`Reflect`, `Shear`
and `Stretch` of a named list, a list literal and a list expression, with the
element kinds the reference transforms, the element copies of the images and
chains with `Dilate` and `ApplyMatrix`."""

from caselib import Cases, mv, setn

cases = Cases("listtransforms")
case = cases.case

TRIANGLE = ["A = (1, 2)", "B = (3, 5)", "C = (-1, 1)"]
# a line, a segment, a ray, a circle, an ellipse, an arc, a sector, a polygon
# and a polyline on the triangle
GEOMETRY = TRIANGLE + [
    "Q = (0, 1)", "g = Line(A, B)", "s = Segment(A, B)", "h = Ray(A, B)",
    "k = Circle(Q, 2)", "c = Ellipse(A, B, C)", "arc = CircularArc(Q, B, C)",
    "sc = CircularSector(Q, B, C)", "p = Polygon(A, B, C)", "pl = PolyLine(A, B, C)",
]
MOVES = [mv("A", 2, 1), mv("B", 1, 4), mv("Q", -1, 3)]

# == Translate

# Points, a vector and nested lists; a named list, a literal and two list
# expressions as the source. A vector stays where it is (`GeoVector.translate`).
case("translate", TRIANGLE + [
    "u = (2, 1)", "l = {A, B, {C, u}, {}}", "t = Translate(l, u)",
    "m = Translate({A, C}, u)", "n = Translate(Sequence((k, 2 k), k, 1, 3), u)",
    "o = Translate(Join({A}, {B}), (1, -1))", "r = Translate(l, (1, -1))",
], [mv("A", 2, 1), mv("B", 1, 4), mv("u", -1, 3), mv("C", 0, 0)])

# Every geometric kind in one list; the circle stays a circle.
case("translate", GEOMETRY + [
    "u = (2, 1)", "l = {g, s, h, k, c, arc, sc, p, pl}", "t = Translate(l, u)",
], MOVES)

# Scalars and texts next to geometry: a scalar after a transformable element
# applies the translation to the retained output again, a leading scalar is
# undefined until the list updates once.
case("translate", TRIANGLE + [
    "u = (2, 1)", "l = {A, 3, true, \"ab\", B}", "t = Translate(l, u)",
    "m = {3, A}", "n = Translate(m, u)", "o = Length(Translate({3, A}, u))",
    "k = 1", "c = If(k > 0, {3, A}, {3, A, C})", "d = Translate(c, u)",
], [mv("A", 2, 1), mv("B", 1, 4), setn("k", 0), setn("k", 1)])

# == Rotate

# An angle about the origin: scalars are copied and nothing else happens.
case("rotate", TRIANGLE + [
    "ang = 0.5", "l = {A, 3, B, {C, 2}}", "t = Rotate(l, ang)", "r = Rotate({A, 3, B}, ang)",
], [setn("ang", 1.2), setn("ang", 0), mv("A", 2, 1)])

# An angle about a point: geometry turns about the point, and a scalar
# after a transformable element turns the retained output once more.
case("rotate", TRIANGLE + [
    "Q = (1, 1)", "ang = 0.5", "l = {A, B}", "t = Rotate(l, ang, Q)", "r = Rotate({A, 3, B}, ang, Q)",
    "u = (2, 1)", "v = Rotate({u, C}, ang, Q)",
], [setn("ang", 1.2), mv("Q", -1, 3), mv("A", 2, 1), setn("ang", -0.75)])

# The geometric kinds about a point.
case("rotate", GEOMETRY + [
    "ang = 0.5", "l = {g, s, h, k, c, arc, sc, p, pl}", "t = Rotate(l, ang, Q)",
], [setn("ang", 1.2), mv("Q", -1, 3), mv("A", 2, 1)])

# A scalar before any transformable element has no retained output to turn.
case("rotate", TRIANGLE + [
    "ang = 0.5", "Q = (1, 1)", "l = {A, B}", "t = Rotate(If(ang > 0, {A, 3}, {3, A}), ang, Q)",
], [setn("ang", -1), setn("ang", 1),
    # the reference refuses a scalar before any transformable element
    {"action": "reject", "line": "r = Rotate({3, A}, ang, Q)"},
    {"action": "reject", "line": "r = Rotate(l, ang, {3})"},
    {"action": "reject", "line": "r = Rotate({\"ab\", true, A}, ang, Q)"}])

# == Mirror and Reflect

# A line and a point as the mirror; `Reflect` is the same command.
case("mirror", TRIANGLE + [
    "Q = (0, 1)", "g = Line(A, B)", "l = {A, B, C}", "t = Mirror(l, g)", "m = Mirror(l, Q)",
    "n = Reflect({A, B}, g)", "u = (2, 1)", "v = Mirror({u, 3, C}, g)",
], [mv("A", 2, 1), mv("B", 1, 4), mv("Q", -1, 3), mv("u", -1, 3)])

# The geometric kinds in a line and in a point: a mirror flips the signed
# area, and mirroring twice is the identity.
case("mirror", GEOMETRY + [
    "g2 = Line(Q, C)", "l = {g, s, h, k, c, arc, sc, p, pl}", "t = Mirror(l, g2)",
    "m = Mirror(l, Q)", "n = Mirror({p, 3, pl}, g2)",
], MOVES)

# A circle as the mirror: the inversion keeps a point, a circle and a part,
# makes a circle of a line and an arc of a segment or a ray, and leaves a
# vector undefined.
case("mirror", TRIANGLE + [
    "Q = (0, 1)", "r = 2", "g = Line(A, B)", "s = Segment(A, B)", "h = Ray(A, B)",
    "k = Circle(Q, r)", "arc = CircumcircularArc(A, B, C)", "sc = CircularSector(Q, B, A)",
    "u = (2, 1)", "l = {A, g, s, h, k, arc, sc, u}", "t = Mirror(l, k)",
], [mv("A", 2, 1), mv("B", 1, 4), setn("r", 3), mv("Q", -1, 3)])

# == Shear and Stretch

# An axis off the origin and a vector as the axis; a circle becomes a general
# conic while the ratio is not 1 and a circle again at 1.
case("shearstretch", TRIANGLE + [
    "Q = (0, 1)", "w = 1", "g = Line(Q, C)", "k = Circle(Q, 2)", "arc = CircularArc(Q, B, C)",
    "p = Polygon(A, B, C)", "l = {A, k, arc, p}", "t = Shear(l, g, w)", "s = Stretch(l, g, w)",
    "u = (2, 1)", "v = Stretch(l, u)",
], [setn("w", 2), setn("w", -1), setn("w", 0), setn("w", 1), mv("u", 1, 3), mv("A", 2, 1)])

# A scalar after geometry is stretched twice; a leading scalar has nothing.
case("shearstretch", TRIANGLE + [
    "Q = (0, 1)", "w = 1", "g = Line(Q, C)", "l = {A, 3, B}",
    "t = Shear(l, g, w)", "s = Stretch(l, g, w)", "h = Line(A, C)", "u = (2, 1)",
], [setn("w", 2), mv("A", 2, 1),
    # the same refusal for every transformation but `Translate` and a
    # rotation about the origin
    {"action": "reject", "line": "m = Mirror({3, A}, g)"},
    {"action": "reject", "line": "m = Shear({3, A}, g, w)"},
    {"action": "reject", "line": "m = Stretch({3, A}, g, w)"},
    {"action": "reject", "line": "m = Stretch({3, A}, u)"},
    {"action": "reject", "line": "m = Dilate({3, A}, w)"}])

# == Curve, function, polygon and polyline leaves and their element copies

# A translated function stays a function; a rotated, sheared or stretched
# one is the curve of its graph over the view, like a rotated curve leaf.
case("leaves", [
    "n = 1", "cv = Curve(t, n t, t, 0, 1)", "f(x) = x^2", "l = {cv, f}", "u = (2, 1)",
    "t = Translate(l, u)", "e = Element(t, 2)", "q = e(3)", "P = Point(Element(t, 1), 0.5)",
    "r = Rotate(l, 30°)", "d = Element(r, 2)", "Q = Point(d, 1)", "L = Length(Element(r, 1), 0, 1)",
], [setn("n", 2), mv("u", 1, 3)])

# A function mirrored in a point stays a function; in a line it is a curve.
case("leaves", [
    "S = (1, 1)", "O = (0, 0)", "H = (1, 1)", "g = Line(O, H)", "cv = Curve(t, t^2, t, 0, 1)",
    "f(x) = x^2", "l = {cv, f}", "p2 = Polygon((0, 0), (2, 0), (0, 2))", "m = Mirror({p2, 3}, S)",
    "ma = Area(Element(m, 1))", "t = Mirror(l, S)", "e = Element(t, 2)", "q = e(3)", "r = Mirror(l, g)",
    "d = Element(r, 2)", "Q = Point(d, 1)", "L = Length(d, 0, 1)",
], [mv("S", -1, 3), mv("H", 1, -1)])

# A rotated, mirrored and sheared polygon and polyline are images of their
# objects: `Element` copies them as a polygon and a polyline of their own.
case("leaves", TRIANGLE + [
    "Q = (1, 1)", "a = 0.5", "w = 1", "g = Line(Q, C)", "p = Polygon(A, B, C)",
    "pl = PolyLine(A, B, C)", "l = {p, pl}",
    "t = Rotate(l, a, Q)", "d = Element(t, 1)", "ar = Area(d)", "V = Vertex(d, 2)",
    "Z = Centroid(d)", "m = Mirror(l, g)", "e = First(m)",
    "s = Shear(l, g, w)", "h = Last(s)", "e2 = Element(h, 1)", "n = Stretch(l, g, w)",
    "na = Area(Element(n, 1))", "x3 = Translate(l, (2, 1))", "xa = Area(Element(x3, 1))",
], [setn("a", 1.2), mv("Q", -1, 3), setn("w", 2), mv("B", 1, 4)])

# An undefined element is undefined in the image and comes back.
case("leaves", TRIANGLE + [
    "i = 1", "Q = (1 / i, 1)", "u = (2, 1)", "h = Line(A, C)", "l = {A, Q, B}", "t = Translate(l, u)",
    "r = Rotate(l, 0.5, Q)", "m = Mirror(l, h)",
], [setn("i", 0), mv("A", 2, 1), setn("i", 2)])

# == Chains with Dilate and ApplyMatrix

case("chain", TRIANGLE + [
    "Q = (1, 1)", "a = 0.5", "n = 2", "u = (2, 1)", "p = Polygon(A, B, C)",
    "cv = Curve(t, t^2, t, 0, 1)", "f(x) = x^2", "m = {{1, 0}, {0, n}}", "l = {p, cv, f, A}",
    "t = Dilate(l, n)", "r = Rotate(t, a, Q)", "v = ApplyMatrix(m, r)",
    "d = Element(v, 1)", "ar = Area(d)", "P = Point(Element(v, 2), 0.5)", "fq = Element(v, 3)",
    "Q2 = Point(fq, 1)", "R = Element(r, 4)",
    "w = ApplyMatrix(m, l)", "x2 = Translate(w, u)", "y2 = Mirror(x2, Q)", "S = Element(y2, 4)",
    "x2a = Area(Element(x2, 1))",
], [setn("n", 3), setn("a", 1.2), mv("Q", -1, 3), setn("n", 0.5), mv("B", 1, 4)])

# The image follows the redefinition of its source list.
case("chain", TRIANGLE + [
    "u = (2, 1)", "E = (2, 2)", "p = Polygon(A, B, C)", "q = Polygon(A, E, C)", "l = {p}",
    "t = Translate(l, u)", "d = Element(t, 1)", "ar = Area(d)",
], [{"action": "redefine", "line": "l = {q}"}, mv("E", 3, 1),
    {"action": "redefine", "line": "l = {p, q}"}, mv("B", 1, 1)])

# == Lists of lists used by Polygon, Sum and Sequence

case("uses", TRIANGLE + [
    "u = (1, 1)", "l = {{A, B, C}, {C, A}}", "t = Translate(l, u)", "p = Polygon(Element(t, 1))",
    "s2 = Element(t, 2)", "S = Sum(s2)", "q = Sequence(Translate({A}, (k, k)), k, 1, 3)",
    "E = Element(Element(q, 2), 1)", "n = Length(q)",
], [mv("A", 2, 1), mv("C", 0, 0)])

# Numbers only: nothing is transformable, so every scalar is undefined.
case("uses", [
    "l = {{1, 2}, {3, 4}}", "t = Translate(l, (1, 0))", "n = Length(t)",
    "m = Rotate(l, 0.5)", "s = Sum(Element(m, 1))",
], [])

# A vector with an infinite coordinate is defined and moves every point
# out of view; a vector that is not defined leaves every element of the
# list undefined, the scalars too, and the list defined. Both come back.
case("translate", TRIANGLE + [
    "i = 1", "u = (1 / i, 1)", "w = (sqrt(i - 1), 1)", "l = {A, 3, B, {C, u}, {}}",
    "t = Translate(l, u)", "o = Translate(l, w)", "n = Length(t)",
], [setn("i", 0), mv("B", 1, 4), setn("i", -1), setn("i", 1)])

# A mirror that is not defined does the same, whatever kind it is.
case("mirror", TRIANGLE + [
    "i = 1", "Q = (1 / i, 1)", "h = Line(A, Q)", "k = Circle(Q, 2)", "l = {A, 3, B, {C}}",
    "m = Mirror(l, h)", "n = Mirror(l, k)", "o = Mirror(l, Q)",
], [setn("i", 0), mv("A", 2, 1), setn("i", 1), setn("i", -2)])

# An inversion makes a curve of a polygon, a polyline, a curve and a
# function; `Element` copies the curves.
case("mirror", TRIANGLE + [
    "Q = (0, 1)", "r = 2", "k = Circle(Q, r)", "p = Polygon(A, B, C)", "pl = PolyLine(A, B, C)",
    "cv = Curve(t, t^2, t, 0, 1)", "f(x) = x^2", "l = {p, pl, cv, f}", "t = Mirror(l, k)",
    "d = Element(t, 1)", "e = Element(t, 2)", "P = Point(d, 1.5)", "R = Point(e, 0.5)",
    "S = Point(Element(t, 4), 1)", "L = Length(Element(t, 3), 0, 1)",
], [mv("A", 2, 1), setn("r", 3), mv("Q", -1, 3)])

# A shear and a stretch along a vector with a start point, and a scalar
# inside a nested list after a point.
case("shearstretch", TRIANGLE + [
    "w = 1", "u = Vector(A, C)", "l = {{A, 3}, B, {u}}", "t = Shear(l, u, w)", "s = Stretch(l, u)",
], [mv("A", 2, 1), mv("C", 0, 0), setn("w", 2)])

# == Images copied out of the list

# `First`, `Last`, `Take` and `Reverse` of a rotated list copy the images:
# the polygon as a polygon, the graphs as curves.
case("leaves", TRIANGLE + [
    "Q = (1, 1)", "a = 0.5", "p = Polygon(A, B, C)", "k = Curve(t, t^2, t, 0, 1)", "f(x) = x^2",
    "l = {p, k, f}", "t = Rotate(l, a, Q)", "h = First(t)", "i = Last(t)", "j = Take(t, 2, 2)",
    "r = Reverse(t)", "d = Element(h, 1)", "ar = Area(d)", "e = Element(i, 1)", "P = Point(e, 0.5)",
    "g = Element(j, 1)", "L = Length(g, 0, 1)", "m = Element(r, 3)", "ma = Area(m)",
], [setn("a", 1.2), mv("Q", -1, 3), mv("B", 1, 4)])

# == Files, undo and redefinition

case("file", TRIANGLE + [
    "u = (2, 1)", "l = {A, B, C}", "t = Translate(l, u)", "D = Element(t, 1)",
], [mv("A", 2, 1), {"action": "reload_ggb"}, mv("B", 1, 4), {"action": "undo"},
    {"action": "redo"}, {"action": "reload_ggb"}, mv("C", 0, 0)])

# A list literal as the source, in a file and through undo.
case("file", TRIANGLE + [
    "u = (2, 1)", "t = Translate({A, B}, u)", "D = Element(t, 1)",
], [mv("A", 2, 1), {"action": "reload_ggb"}, mv("B", 1, 4), {"action": "undo"},
    {"action": "redo"}, mv("A", -1, 2), {"action": "reload_ggb"}, mv("B", 3, 5)])

case("file", TRIANGLE + [
    "u = (2, 1)", "a = 0.5", "Q = (0, 1)", "l = {A, B}", "t = Rotate(l, a, Q)",
], [{"action": "redefine", "line": "t = Translate(l, u)"}, mv("A", 2, 1),
    {"action": "redefine", "line": "t = Mirror(l, Q)"}, mv("B", 1, 4),
    {"action": "reload_ggb"}, mv("A", -1, 2),
    {"action": "add", "line": "E = Element(t, 2)"}, {"action": "undo"}, mv("B", 3, 5)])

# == Complex numbers keep their coordinate style

case("complex", [
    "A = 1 + 2i", "B = 3 - i", "l = {A, B, (1, 2)}", "t = Translate(l, (1, 1))",
    "r = Mirror(l, (0, 0))", "tx = Text(t)", "ty = Text(r)", "E = Element(t, 1)", "te = Text(E)",
    "n = Rotate(l, 90°)", "tn = Text(n)", "s = Shear(l, xAxis, 1)", "ts = Text(s)",
    "v = (2, 1)", "w = Stretch(l, v)", "tw = Text(w)",
], [mv("A", 3, 4)])

# == Arguments written as commands, mirrors of other classes

# The vector, the line, the circle and the centre written as a command.
case("uses", TRIANGLE + [
    "Q = (0, 1)", "l = {A, B, C}", "t = Translate(l, Vector(A, B))", "m = Mirror(l, Line(Q, B))",
    "k = Mirror(l, Circle(Q, 2))", "s = Shear(l, Line(Q, B), 2)", "h = Stretch(l, Vector(A, C))",
    "r = Rotate(l, 0.5, Midpoint(A, B))", "q = Mirror({A, B}, x = 1)",
], [mv("A", 2, 1), mv("Q", -1, 3), mv("B", 1, 4)])

# A conic that is not a circle moves no element: a point keeps its place, the
# other kinds are left undefined or as they are. At a circle it inverts.
case("mirror", TRIANGLE + [
    "D = (3, 5)", "c = Ellipse(B, D, C)", "Q = (0, 1)", "l = {A, {C, 2}, Q}", "m = Mirror(l, c)",
    "g = Line(A, Q)", "o = Mirror({g, Q}, c)",
], [mv("D", 2, 5), mv("A", 2, 1), mv("D", 3, 5)])

# Undefined arguments of the others leave the list defined.
case("rotate", TRIANGLE + [
    "i = 1", "a = sqrt(i)", "Q = (sqrt(i), 1)", "g = Line(Q, C)", "u = (i, 0)", "l = {A, {B, 3}, C}",
    "t = Rotate(l, a)", "r = Rotate({A, B}, 0.5, Q)", "s = Shear({A, B}, g, 2)",
    "h = Stretch({A, B}, g, a)", "n = Stretch({A, B}, u)",
], [setn("i", -1), mv("A", 2, 1), setn("i", 0), setn("i", 4)])

# A list that an undefined mirror left undefined, as the source of others.
case("chain", TRIANGLE + [
    "i = 1", "Q = (sqrt(i), 1)", "u = (2, 1)", "l = {A, B}", "m = Mirror(l, Q)", "t = Translate(m, u)",
    "E = Element(m, 1)", "F = Element(t, 1)", "n = Length(m)",
    "w = m + u", "v = ApplyMatrix({{0, 1}, {1, 0}}, m)", "d = Dilate(m, 2)",
], [setn("i", -1), setn("i", 4), mv("A", 2, 1)])

# Lines, conics and parts through a rotation and a dilation, in both orders.
case("chain", GEOMETRY + [
    "ang = 0.5", "n = 2", "l = {g, s, h, k, c, arc, sc, p, pl}", "r = Rotate(l, ang, Q)",
    "dr = Dilate(r, n, A)", "dl = Dilate({g, s, h, k, c, p, pl}, n)", "md = Mirror(dl, Q)",
], [setn("n", -1.5), setn("ang", 1.2), mv("B", 1, 4)])

cases.write()
