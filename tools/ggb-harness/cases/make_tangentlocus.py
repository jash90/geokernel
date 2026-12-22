#!/usr/bin/env python3
"""Writes cases/tangentlocus.json: loci whose moving part runs through a tangent.

A locus copies its construction, so the copy owns a tangent algorithm of its
own. Two parts of that algorithm decide the samples. A point on the conic as
a path is incident by construction, also far out where the quadratic test
overflows, and then the tangent is the polar, whose coefficients may be
infinite. A point off the conic keeps the order in which its two tangent
points were found.

The hyperbolas leave their open ends through such samples. The copy lives as
long as its locus. Each update puts the live lines into it, but not the
private tangent points, which are those of the last sample, and matches these
with the points of the live position. A locus over a slider ends at the start
of the interval, so its two tangents can change places with every update. The
window of the view decides the samples, as in the `locus` group.

New cases go at the end of their topic and new topics at the end of the file,
so that existing ids keep their meaning.
"""

from caselib import Cases, mv, num, pt, setn

cases = Cases("tangentlocus")
case = cases.case


def run(line):
    return {"action": "run", "line": line}


def mirrored(q, tangent="g"):
    """The image `R` of the free point `Q` in the tangent, and its locus."""
    return [pt("Q", *q), f"R = Reflect(Q, {tangent})", "L = Locus(R, P)"]


# ------------------------------------------------ a point on its own conic
case("hyperbola", [pt("F", -1, 0), pt("G", 3, 2), "h = Hyperbola(F, G, 1)", "P = Point(h)",
                   "g = Tangent(P, h)"] + mirrored((1, 3)), [])
case("hyperbola", [pt("F", -3, 0), pt("G", 3, 0), "h = Hyperbola(F, G, 2)", "P = Point(h)",
                   "g = Tangent(P, h)"] + mirrored((2, -1)), [mv("Q", 1, 2)])
# P itself is far out, where the quadratic test fails for the live tangent too
case("hyperbola", [pt("F", -1, 0), pt("G", 3, 2), "h = Hyperbola(F, G, 1)", "P = Point(h, 0.01)",
                   "g = Tangent(P, h)"] + mirrored((1, 3)), [mv("Q", 2, 1)])
# the reflection of the focus stays on the directrix
case("parabola", [pt("A", 0, -1), pt("B", 4, 1), "d = Line(A, B)", pt("F", 1, 3), "k = Parabola(F, d)",
                  "P = Point(k)", "g = Tangent(P, k)", "R = Reflect(F, g)", "L = Locus(R, P)"], [mv("F", 0, 3)])
case("ellipse", [pt("F", -1, 0), pt("G", 2, 1), "e = Ellipse(F, G, 3)", "P = Point(e)",
                 "g = Tangent(P, e)"] + mirrored((1, 4)), [mv("Q", 3, -1)])

# ----------------------------------------------- a point off the conic
pair = ["R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"]
loci = ["L = Locus(R, P)", "M = Locus(S, P)"]
case("outside", [pt("O", 0, 0), "c = Circle(O, 3)", "P = Point(c)", pt("F", -1, 0), pt("G", 1, 0.5),
                 "e = Ellipse(F, G, 1.5)", "g = Tangent(P, e)", pt("Q", 2, 1)] + pair + loci, [mv("Q", -1, 2)])
# P crosses the circle on a segment, which is undefined for a while; a locus
# over a path ends at the live position, so the tangents keep their places
case("segment", [pt("O", 0, 0), "c = Circle(O, 1)", pt("A", -3, 0.5), num("n", 1), "B = (7, sqrt(n) / 2)",
                 "s = Segment(A, B)", "P = Point(s, 0.5)", "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + loci,
     [setn("n", -1), setn("n", 1), mv("Q", 1, 2)])


# a slider moves P along a chord line: both tangents become undefined inside
# the circle and come back
def slider(position):
    return ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, 1)", f"P = ({position}, 0.5)", "g = Tangent(P, c)",
            pt("Q", 2, 1)] + pair


slider_loci = ["L = Locus(R, a)", "M = Locus(S, a)"]
late_loci = [run(line) for line in slider_loci]
case("slider", slider("a + 2") + slider_loci, [mv("Q", 1, 2), setn("a", -4), mv("Q", 2, 1)])
# the pair was defined before the slider put P into the circle
case("slider", slider("a + 2"), [setn("a", -2)] + late_loci + [mv("Q", 1, 2), setn("a", 0), mv("Q", 2, 1)])
# the same after the pair crossed the circle once
case("slider", slider("a + 2"),
     [setn("a", -4), setn("a", -2)] + late_loci + [mv("Q", 1, 2), setn("a", 0), mv("Q", 2, 1)])
# the pair is read from a file with P inside the circle, so it starts undefined
case("slider", slider("a + 2"),
     [setn("a", -2), {"action": "reload_ggb"}] + late_loci + [mv("Q", 1, 2), setn("a", 0), mv("Q", 2, 1)])
# a sampling that leaves the points as they were still moves the copy on
case("slider", slider("a + 2") + [num("k", 0), "T = (a, k * x(R) * x(R))", "L = Locus(T, a)"],
     [mv("Q", 1, 2), setn("k", 1), mv("Q", 2, 1)])
# without a defined sample the copy keeps the points it had
case("slider", [num("n", 1)] + slider("a + 2 sqrt(n)") + slider_loci,
     [setn("n", -1), setn("n", 1), mv("Q", 1, 2)])
# opening a file makes the locus and then updates the construction
case("slider", slider("a + 2") + slider_loci,
     [{"action": "reload_ggb"}, mv("Q", 1, 2), {"action": "reload_ggb"}, mv("Q", 2, 1)])

# ------------------------------------------------------ parallel tangents
# the line turns with P
case("direction", [pt("O", 0, 0), "c = Circle(O, 3)", "P = Point(c)", "l = Line(O, P)", pt("F", -1, 0),
                   pt("G", 1, 0.5), "e = Ellipse(F, G, 1.5)", "g = Tangent(l, e)", pt("Q", 2, 1)] + pair + loci,
     [mv("Q", -1, 2)])
cases.write()
