#!/usr/bin/env python3
"""Writes cases/tangentlocus.json: loci whose moving part runs through a tangent.

A point on the conic as a path is incident by construction, also far out where
the quadratic test overflows, and then the tangent is the polar, whose
coefficients may be infinite. The hyperbolas leave their open ends through such
samples. The window of the view decides the samples, as in the `locus` group.

In the other cases the point is off the conic. The locus samples a copy of its
construction, which keeps the order of the two tangent points between two
updates, so the tangents can change places with every update of the locus.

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
# the pair has had two points only once when the loci are made
case("creation", slider(), [setn("a", -2), {"action": "reload_ggb"}, setn("a", 0)] + late_loci)
# a pair made with P inside the circle has no order when P comes onto it
case("creation", slider() + slider_loci,
     [setn("a", -2), {"action": "reload_ggb"}, setn("a", -2 + 0.75 ** 0.5), mv("Q", 1, 2)])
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
# the quarter arc never holds both tangent points
case("short", ["a = Slider(0, 6, 0.1)", pt("O", 0, 0), "c = CircularArc(O, (1, 0), (0, 1))", "P = (3cos(a), 3sin(a))",
               "g = Tangent(P, c)", pt("Q", 2, 1), "R = Reflect(Q, g)", "L = Locus(R, a)"], [mv("Q", 1, 2), setn("a", 2)])
# a parabola has one tangent parallel to a line
case("contact", ["p: y = x^2", "a = Slider(-5, 5, 0.1)", "l = Line((0, 0), (a + 2, 1))", "g = Tangent(l, p)",
                 "T = Intersect(g, p, 1)", "L = Locus(T, a)"], [setn("a", 1), setn("a", -4)])

# ------------------------------------------- the order between two updates
undo, redo, reload_ggb = ({"action": name} for name in ("undo", "redo", "reload_ggb"))
change, back = mv("Q", 1, 2), mv("Q", 2, 1)
# every update starts from the end of the previous one
case("slider", slider() + slider_loci, [change, setn("a", -4), back])
case("slider", slider(), [setn("a", -2)] + late_loci + [change, setn("a", 0), back])
case("slider", slider(), [setn("a", -4), setn("a", -2)] + late_loci + [change, setn("a", 0), back])
case("slider", slider(), [setn("a", -2), reload_ggb] + late_loci + [change, setn("a", 0), back])
case("slider", slider() + [num("k", 0), "T = (a, k * x(R) * x(R))", "L = Locus(T, a)"],
     [change, setn("k", 1), back])
case("slider", [num("n", 1)] + slider("a + 2 sqrt(n)") + slider_loci, [setn("n", -1), setn("n", 1), change])
case("slider", slider() + slider_loci, [reload_ggb, change, reload_ggb, back])
case("moved", slider() + slider_loci, [mv("O", 0, 1)])
case("moved", [num("b", 0.5), "a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, 1)", "P = (a + 2, b)",
               "g = Tangent(P, c)", pt("Q", 2, 1)] + pair + slider_loci, [setn("b", -0.5)])
case("undo", slider() + slider_loci, [change, reload_ggb, back, undo, mv("Q", 1, 1)])
# the pair changed places before the loci are made
exchanged = [setn("a", -2), reload_ggb, setn("a", 0), setn("a", -4)] + late_loci
case("creation", slider(), exchanged)
# P comes onto the circle, or so close to it that both points are one
for close in (-2 - 0.75 ** 0.5, -2.866026):
    case("creation", slider(), exchanged + [setn("a", close), setn("a", -4)])
case("creation", slider(), exchanged + [setn("a", -2), change])
case("creation", slider(conic="Circle(O, sqrt(2 - a) / 2)"),
     [setn("a", -2), reload_ggb, setn("a", 1), setn("a", -5)] + late_loci + [setn("a", 2.5), change])

# only a part of the circle takes tangent points; a point outside it is
# missing and the other keeps its place
points = "(O, (0.1736, -0.985), (-0.5, 0.866))"
arc, sector = f"CircularArc{points}", f"CircularSector{points}"
for conic in (arc, sector):
    case("part", slider(conic=conic) + slider_loci, [change])
    for inside in (-5, -2):
        case("part", slider(conic=conic) + slider_loci, [setn("a", inside), change, setn("a", 0)])
        case("part", slider(conic=conic), [setn("a", inside)] + late_loci + [change, setn("a", 0)])


def oval(position, bounds):
    """A stretched arc and a tangent from `position`."""
    return [f"a = Slider({bounds}, 0.1)", pt("O", 0, 0), f"b = {arc}", "n: x = 0", "c = Stretch(b, n, 1.5)",
            f"P = ({position}, 0.5)", "g = Tangent(P, c)", pt("Q", 2, 1)]


whole = oval("a + 2", "-5, 5") + pair + slider_loci
case("part", whole, [setn("a", -2), change, setn("a", 0)])
case("part", whole, [setn("a", -2), reload_ggb, change, setn("a", 0)])
case("part", [pt("O", 0, 0), f"c = {arc}", "k = Circle(O, 3)", "P = Point(k)", "g = Tangent(P, c)",
              pt("Q", 2, 1)] + pair + loci, [change])
# only one point is on the arc when the tangents are made
single = ["R = Reflect(Q, g)", "L = Locus(R, a)"]
case("part", ["a = Slider(-2, 8, 0.1)", pt("O", 0, 0), f"c = {arc}", "P = (a - 3, 0.5)", "g = Tangent(P, c)",
              pt("Q", 2, 1)] + single, [change, back])
case("part", oval("a - 3", "0, 10") + single, [change, back])
case("part", ["a = Slider(-15, 1, 0.1)", pt("O", 0, 0), f"b = {arc}", "l: -3x + (a + 7) y = 0", "g = Tangent(l, b)",
              pt("Q", 2, 1)] + pair + slider_loci[:1], [change, back])

# P comes onto the conic before or after the loci are made
unit, on = "Circle(O, 1)", setn("k", 1)
ring = [num("r", 3), pt("O", 0, 0), "d = Circle(O, r)", "c = Circle(O, 1)", "P = Point(d)", "g = Tangent(P, c)",
        pt("Q", 2, 1)] + pair
case("incident", turning("CircularArc(O, (0.28, -0.96), (-0.6, 0.8))", on_circle), [on, change, setn("k", 2)])
case("incident", crossing("CircularArc(O, (0.6, 0.8), (0.6, -0.8))"), [setn("a", -5), change, setn("a", 0)])
case("newly", turning(unit, on_circle)[:-2], [on] + late_loci + [setn("k", 2), on])
case("newly", ring, [setn("r", 1)] + [run(line) for line in loci] + [setn("r", 3), setn("r", 1)])
case("newly", crossing(unit)[:-2], [setn("a", -5)] + late_loci + [change])
case("redone", turning(unit, on_circle), [on, undo, redo, undo])
case("redone", ring + loci, [setn("r", 1), undo, redo])
case("redone", crossing(unit), [setn("a", -5), undo, redo])
case("reopened", turning(unit, on_circle), [on, reload_ggb, setn("k", 2), on])
case("reopened", ring + loci, [setn("r", 1), reload_ggb, setn("r", 3)])
case("reopened", crossing(unit), [setn("a", -5), reload_ggb])
case("reopened", turning(unit, on_circle) + [pt("Z", 5, 5)],
     [on, reload_ggb, setn("k", 2), on, {"action": "delete", "label": "Z"}])
cases.write()
