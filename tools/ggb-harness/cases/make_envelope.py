"""Record implicit envelopes from moving lines and circles."""

from caselib import Cases, mv, setn

cases = Cases("envelope")
cases.case("parabola", ["A = (-3, -1)", "B = (3, -1)", "F = (0, 1)", "g = Line(A, B)",
                        "P = Point(g)", "b = PerpendicularBisector(P, F)", "c = Envelope(b, P)"],
           [mv("F", 0, -1), mv("F", 1, 2), mv("B", 3, 1)])
cases.case("circle", ["O = (0, 0)", "A = (2, 0)", "k = Circle(O, A)", "P = Point(k)",
                      "g = Line(O, P)", "n = PerpendicularLine(P, g)", "c = Envelope(n, P)"],
           [mv("A", 0, 0), mv("A", 3, 0), mv("O", 1, 1)])
cases.case("circle", ["A = (-3, 0)", "B = (3, 0)", "g = Line(A, B)", "P = Point(g)",
                      "r = 2", "k = Circle(P, r)", "c = Envelope(k, P)"],
           [mv("B", -3, 0), mv("B", 3, 0)])
cases.case("circle", ["A = (-3, 0)", "B = (3, 0)", "R = (-3, 2)", "s = Segment(A, R)",
                      "g = Line(A, B)", "P = Point(g)", "k = Circle(P, s)", "c = Envelope(k, P)"],
           [mv("R", -3, 1), mv("R", -3, 0), mv("R", -3, 2), mv("B", 3, 2)])
cases.case("circle", ["A = (-3, 0)", "B = (3, 0)", "F = (1, 2)", "g = Line(A, B)", "P = Point(g)",
                      "k = Circle(P, F)", "c = Envelope(k, P)"],
           [mv("F", 1, 0), mv("F", 1, -2), mv("B", -3, 0), mv("B", 3, 0)])
cases.case("circle", ["A = (-3, 0)", "B = (3, 0)", "g = Line(A, B)", "P = Point(g)",
                      "r = Slider(0, 5, 1)", "k = Circle(P, r)", "c = Envelope(k, P)"],
           [setn("r", 2), setn("r", 0), setn("r", 3)])
cases.case("circle", ["A = (-3, 0)", "B = (3, 0)", "g = Line(A, B)", "P = Point(g)",
                      "F = (0, 0)", "k = Circle(P, F)", "c = Envelope(k, P)"],
           [mv("F", 0, 2), mv("F", 0, 0), mv("F", 0, -2)])
# Classical envelopes of lines and circles driven along a line or a circle.
cases.case("classic", ["O = (0, 0)", "R = (3, 0)", "k = Circle(O, R)", "P = Point(k)",
                       "F = (1, 1)", "b = PerpendicularBisector(P, F)", "c = Envelope(b, P)"],
           [mv("F", 2, 0), mv("F", 5, 1)])
cases.case("classic", ["O = (0, 0)", "R = (3, 0)", "k = Circle(O, R)", "P = Point(k)",
                       "F = (1, 0)", "g = Line(F, P)", "n = PerpendicularLine(P, g)",
                       "c = Envelope(n, P)"], [mv("F", 0, 2), mv("F", 4, 0)])
cases.case("classic", ["A = (-3, -1)", "B = (3, -1)", "g = Line(A, B)", "P = Point(g)",
                       "F = (0, 2)", "h = Line(F, P)", "n = PerpendicularLine(P, h)",
                       "c = Envelope(n, P)"], [mv("F", 1, 3), mv("B", 3, 1)])
cases.case("classic", ["A = (-3, -1)", "B = (3, -1)", "g = Line(A, B)", "P = Point(g)",
                       "F = (0, 2)", "k = Circle(P, F)", "c = Envelope(k, P)"],
           [mv("F", 1, 3)])
cases.case("classic", ["O = (0, 0)", "R = (2, 0)", "k = Circle(O, R)", "P = Point(k)",
                       "F = (3, 0)", "j = Circle(P, F)", "c = Envelope(j, P)"],
           [mv("F", 1, 0)])

# The mover's path: a segment, a ray, a conic, a circular part or an implicit
# curve. The reference reads the equation of a path it has no symbolic
# translation for from its text.
ELLIPSE = ["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)", "P = Point(k)",
           "Q = (1, 1)"]
for carrier in ("Segment", "Ray"):
    cases.case("carrier", ["A = (-3, -1)", "B = (3, -1)", f"g = {carrier}(A, B)", "P = Point(g)",
                           "F = (0, 1)", "b = PerpendicularBisector(P, F)", "c = Envelope(b, P)"],
               [mv("F", 0, -1), mv("F", 1, 2)])
cases.case("carrier", ELLIPSE + ["b = PerpendicularBisector(P, Q)", "c = Envelope(b, P)"],
           [mv("Q", 2, 0)])
cases.case("carrier", ["F = (-2, 0)", "G = (2, 0)", "T = (1.5, 0)", "k = Hyperbola(F, G, T)",
                       "P = Point(k)", "Q = (1, 1)", "b = PerpendicularBisector(P, Q)",
                       "c = Envelope(b, P)"],
           [mv("Q", 2, 0)])
cases.case("carrier", ["D = (-3, -1)", "E = (3, -1)", "d = Line(D, E)", "F = (0, 1)",
                       "k = Parabola(F, d)", "P = Point(k)", "Q = (0, 2)",
                       "b = PerpendicularBisector(P, Q)", "c = Envelope(b, P)"],
           [mv("Q", 1, 3)])
cases.case("carrier", ELLIPSE + ["j = Circle(P, Q)", "c = Envelope(j, P)"], [mv("Q", 2, 0)])
cases.case("carrier", ELLIPSE + ["g = Line(F, P)", "n = PerpendicularLine(P, g)",
                                 "c = Envelope(n, P)"], [])
cases.case("carrier", ["O = (0, 0)", "R = (3, 0)", "k = Circle(O, R)", "A = (0, 3)",
                       "s = CircularArc(O, R, A)", "P = Point(s)", "Q = (1, 1)",
                       "b = PerpendicularBisector(P, Q)", "c = Envelope(b, P)"],
           [mv("Q", 2, 0)])
cases.case("carrier", ["k: x^2 + y^2 = 9", "P = Point(k)", "Q = (1, 1)",
                       "b = PerpendicularBisector(P, Q)", "c = Envelope(b, P)"],
           [mv("Q", 2, 0)])

for part in ("CircumcircularArc(R, A, O)", "Semicircle(R, A)"):
    cases.case("carrier", ["O = (0, 0)", "R = (3, 0)", "A = (0, 3)", f"s = {part}", "P = Point(s)",
                           "Q = (1, 1)", "b = PerpendicularBisector(P, Q)", "c = Envelope(b, P)"],
               [mv("Q", 2, 0)])
# A family of circular parts.
cases.case("carrier", ["A = (-3, -1)", "B = (3, -1)", "g = Line(A, B)", "P = Point(g)",
                       "F = (0, 2)", "D = (1, 4)", "s = CircularArc(P, F, D)",
                       "c = Envelope(s, P)"], [mv("F", 1, 3)])

for part in ("CircumcircularArc(P, F, D)", "CircumcircularSector(F, P, D)",
             "CircumcircularArc(F, D, P)", "Semicircle(P, F)", "Semicircle(F, P)",
             "CircularSector(P, F, D)", "CircularArc(F, P, D)"):
    cases.case("carrier", ["A = (-3, -1)", "B = (3, -1)", "g = Line(A, B)", "P = Point(g)",
                           "F = (0, 2)", "D = (1, 4)", f"s = {part}", "c = Envelope(s, P)"],
               [mv("F", 1, 3)] if part.startswith("Semi") else [])

undo, redo, reload_ggb = {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}
# Operands without a name.
LINE = ["A = (-3, -1)", "B = (3, 1)", "g = Line(A, B)", "P = Point(g)", "Q = (1, 2)", "O = (0, 4)", "l = {1, 2}"]
CIRCLE = ["A = (0, 0)", "B = (2, 0)", "k = Circle(A, B)", "P = Point(k)", "Q = (1, 1)", "O = (0, 4)", "l = {1, 2}"]
for path in (LINE, CIRCLE):
    for operand in ("PerpendicularBisector(P, Q)", "Line(Q, P)", "Circle(P, Q)", "PerpendicularLine(P, Line(P, Q))",
                    "PerpendicularBisector(P, Element({Q, O}, 1))"):
        cases.case("unnamed", path + [f"c = Envelope({operand}, P)"],
                   [mv("Q", 2, 0), {"action": "redefine", "line": "Q = (0, 3)"}, undo, redo, reload_ggb])

cases.write()
