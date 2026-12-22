#!/usr/bin/env python3
"""Writes cases/tangentlocus.json: loci whose moving part runs through a tangent.

A locus samples a copy of its construction, so the copy owns a tangent
algorithm of its own. Two parts of that algorithm decide the samples. A point
on the conic as a path is incident by construction, also far out where the
quadratic test overflows, and then the tangent is the polar, whose
coefficients may be infinite. A point off the conic keeps the order in which
its two tangent points were found.

The hyperbolas leave their open ends through such samples. The window of the
view decides the samples, as in the `locus` group.

The copy lives as long as its locus and keeps its private tangent points
between two updates, so the two tangents of a locus over a slider can change
places with every update. The port starts from the live pair each time (see
DIFFERENCES.md). The updates in this group leave the order as it is.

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
# P crosses the circle on a segment, which is undefined for a while
case("segment", [pt("O", 0, 0), "c = Circle(O, 1)", pt("A", -3, 0.5), num("n", 1), "B = (7, sqrt(n) / 2)",
                 "s = Segment(A, B)", "P = Point(s, 0.5)", "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + loci,
     [setn("n", -1), setn("n", 1), mv("Q", 1, 2)])

# ------------------------------------------------------ parallel tangents
# the line turns with P
case("direction", [pt("O", 0, 0), "c = Circle(O, 3)", "P = Point(c)", "l = Line(O, P)", pt("F", -1, 0),
                   pt("G", 1, 0.5), "e = Ellipse(F, G, 1.5)", "g = Tangent(l, e)", pt("Q", 2, 1)] + pair + loci,
     [mv("Q", -1, 2)])


# ------------------------------------------------------------ a slider
# it moves P along a chord line: both tangents become undefined inside the
# circle and come back
def slider(position="a + 2", conic="Circle(O, 1)"):
    return ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), f"c = {conic}", f"P = ({position}, 0.5)", "g = Tangent(P, c)",
            pt("Q", 2, 1)] + pair


slider_loci = ["L = Locus(R, a)", "M = Locus(S, a)"]
late_loci = [run(line) for line in slider_loci]
# the loci are made while P is in the circle: at first, after the pair
# crossed the circle once, and after opening a file saved that way
case("creation", slider(), [setn("a", -2)] + late_loci)
case("creation", slider(), [setn("a", -4), setn("a", -2)] + late_loci)
case("creation", slider(), [setn("a", -2), {"action": "reload_ggb"}] + late_loci)
# the loci are made while both tangents are defined and have changed places:
# the file starts the pair anew inside the circle, and P then jumps across it
case("creation", slider(), [setn("a", -2), {"action": "reload_ggb"}, setn("a", 0), setn("a", -4)] + late_loci)
# then P comes onto the circle, where both points are the same, or so close
# to it that both lie on the first tangent
for close in (-2 - 0.75 ** 0.5, -2.866026):
    case("creation", slider(), [setn("a", -2), {"action": "reload_ggb"}, setn("a", 0), setn("a", -4)] + late_loci
         + [setn("a", close), setn("a", -4)])
# the pair has had two points only once when the loci are made
case("creation", slider(), [setn("a", -2), {"action": "reload_ggb"}, setn("a", 0)] + late_loci)
# a pair that changed places loses its order inside the circle
case("creation", slider(), [setn("a", -2), {"action": "reload_ggb"}, setn("a", 0), setn("a", -4)] + late_loci
     + [setn("a", -2), mv("Q", 1, 2)])
# the first two samples with tangents are on opposite sides of the circle
jump = ["a = Slider(-0.5, 4.5, 0.01)", pt("O", 0, 0), "c = Circle(O, 0.2)", "P = (12a + 5.75, 0.05)",
        "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + slider_loci
case("jump", jump, [setn("a", -0.48), mv("Q", 1, 2)])
case("jump", jump, [setn("a", -0.48), {"action": "reload_ggb"}, mv("Q", 1, 2)])
case("moved", slider() + slider_loci, [mv("O", -3, -1)])

# the tangents become undefined together with the circle and P, or with the
# circle and the line they are parallel to
case("undefined", [num("n", 1)] + slider("a + 2 sqrt(n)", "Circle(O, sqrt(n))") + slider_loci,
     [setn("n", -1), setn("n", 1)])
case("undefined", [num("n", 1), "a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, sqrt(n))",
                   "l = Line(O, (a, 3 sqrt(n)))", "g = Tangent(l, c)", pt("Q", 2, 1)] + pair + slider_loci,
     [setn("n", -1), setn("n", 1)])
# only the tracing point becomes undefined
case("undefined", [num("n", 1)] + slider() + ["T = (x(R), sqrt(n) y(R))", "L = Locus(T, a)"],
     [setn("n", -1), setn("n", 1)])


# ---------------------------------------------------- an arc or a sector
# only a part of the circle takes tangent points
def part(kind):
    return f"{kind}(O, (0.1736, -0.985), (-0.5, 0.866))"


case("part", slider(conic=part("CircularArc")) + slider_loci, [mv("Q", 1, 2)])
# P is inside the circle, where no tangent point is on the arc
case("part", slider(conic=part("CircularArc")) + slider_loci, [setn("a", -2), mv("Q", 1, 2), setn("a", 0)])
oval = ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), f"b = {part('CircularArc')}", "n: x = 0", "c = Stretch(b, n, 1.5)",
        "P = (a + 2, 0.5)", "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + slider_loci
case("part", oval, [setn("a", -2), mv("Q", 1, 2), setn("a", 0)])
case("part", [pt("O", 0, 0), f"c = {part('CircularArc')}", "k = Circle(O, 3)", "P = Point(k)", "g = Tangent(P, c)",
              pt("Q", 2, 1)] + pair + loci, [mv("Q", 1, 2)])
case("part", slider(conic=part("CircularSector")) + slider_loci, [mv("Q", 1, 2)])
case("part", oval, [setn("a", -2), {"action": "reload_ggb"}, mv("Q", 1, 2), setn("a", 0)])
# the pair is made with one tangent point on the arc, which goes to the first
# tangent whatever its place in the natural order. The second locus depends
# on the memory of the copy.
def moved(script, bounds):
    """The same script with P 5 to the left, another slider and one locus.
    A tangent that is alone has no index."""
    text = [line.replace("a + 2", "a - 3").replace("-5, 5", bounds).replace("g_1", "g") if isinstance(line, str)
            else line for line in script]
    return [line for line in text if line not in (pair[1], slider_loci[1])]


case("part", moved(slider(conic=part("CircularArc")) + slider_loci, "-2, 8"), [mv("Q", 1, 2), mv("Q", 2, 1)])
case("part", moved(oval, "0, 10"), [mv("Q", 1, 2), mv("Q", 2, 1)])
case("part", ["a = Slider(-15, 1, 0.1)", pt("O", 0, 0), f"b = {part('CircularArc')}", "l: -3x + (a + 7) y = 0",
              "g = Tangent(l, b)", pt("Q", 2, 1)] + pair + slider_loci[:1], [mv("Q", 1, 2), mv("Q", 2, 1)])


# ------------------------------------------- P comes onto the conic later
# A tangent algorithm hides its second tangent if it was made with P on the
# conic, until P leaves it. These pairs and loci are made with P off the
# conic, so both tangents stay, also in the samples.
def turning(conic, position, k=2, bounds="0, 6", before=()):
    """`P` moves along the conic for k = 1, and off it for the given `k`."""
    return [num("k", k), f"a = Slider({bounds}, 0.1)", pt("O", 0, 0), *before, f"c = {conic}", f"P = {position}",
            "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + slider_loci


def crossing(conic):
    """`P` is on the conic at the minimum of the slider."""
    return ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), f"c = {conic}", "P = (a + 4, 0)", "g = Tangent(P, c)",
            pt("Q", 2, 1)] + pair + slider_loci


on_circle = "(k cos(a), k sin(a))"
focal_points = [pt("F", -1, 0), pt("G", 1, 0)]
case("incident", turning("Circle(O, 1)", on_circle), [setn("k", 1), mv("Q", 1, 2), setn("k", 2)])
case("incident", turning("Circle(O, 1)", on_circle), [setn("k", 1), {"action": "undo"}])
case("incident", [num("r", 3), pt("O", 0, 0), "d = Circle(O, r)", "c = Circle(O, 1)", "P = Point(d)",
                  "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + loci, [setn("r", 1), mv("Q", 1, 2), setn("r", 3)])
case("incident", crossing("Circle(O, 1)"), [setn("a", -5), mv("Q", 1, 2), setn("a", 0)])
case("incident", turning("Ellipse(F, G, 2)", "(2k cos(a), sqrt(3) k sin(a))", before=focal_points),
     [setn("k", 1), mv("Q", 1, 2), setn("k", 2)])
case("incident", turning("Hyperbola(F, G, 0.6)", "(0.6k cosh(a), 0.8sinh(a))", 0.5, "-2, 2", focal_points),
     [setn("k", 1), mv("Q", 1, 2), setn("k", 0.5)])
# on an arc: P leaves the part while it stays on the circle
case("incident", turning("CircularArc(O, (0.28, -0.96), (-0.6, 0.8))", on_circle),
     [setn("k", 1), mv("Q", 1, 2), setn("k", 2)])
case("incident", crossing("CircularArc(O, (0.6, 0.8), (0.6, -0.8))"), [setn("a", -5), mv("Q", 1, 2), setn("a", 0)])
cases.write()
