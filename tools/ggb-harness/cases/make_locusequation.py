"""Record implicit equations from point constructions and conditions."""

from caselib import Cases, mv

cases = Cases("locusequation")
circle = ["O = (1, 2)", "A = (4, 2)", "k = Circle(O, A)", "P = Point(k)",
          "M = Midpoint(O, P)"]
cases.case("circle", circle + ["c = LocusEquation(M, P)"],
           [mv("A", 1, 2), mv("A", 5, 2), mv("O", 0, 0)])
cases.case("circle", circle + ["l = Locus(M, P)", "c = LocusEquation(l)"],
           [mv("A", 5, 2), mv("O", 0, 0)])

directrix = ["A = (-3, -1)", "B = (3, -1)", "F = (0, 1)", "g = Line(A, B)",
             "P = Point(g)", "n = PerpendicularLine(P, g)", "b = PerpendicularBisector(P, F)",
             "M = Intersect(n, b)"]
cases.case("parabola", directrix + ["c = LocusEquation(M, P)"],
           [mv("F", 0, -1), mv("F", 1, 2), mv("B", 3, 1)])
cases.case("midpoint", ["A = (-3, -1)", "B = (3, -1)", "F = (2, 3)", "g = Line(A, B)",
                        "P = Point(g)", "M = Midpoint(P, F)", "c = LocusEquation(M, P)"],
           [mv("B", -3, -1), mv("B", 3, 1)])

cases.case("conchoid", ["O = (0, 0)", "A = (1, -2)", "B = (1, 2)", "g = Line(A, B)",
                        "P = Point(g)", "h = Line(O, P)", "a = 2", "k = Circle(P, a)",
                        "M = Intersect(h, k, 1)", "c = LocusEquation(M, P)"],
           [mv("B", 1, -2), mv("B", 1, 3), mv("O", -1, 0)])
cases.case("conchoid", ["O = (0, 0)", "A = (1, -2)", "B = (1, 2)", "R = (2, 0)",
                        "g = Line(A, B)", "P = Point(g)", "h = Line(O, P)", "a = Distance(O, R)",
                        "k = Circle(P, a)", "M = Intersect(h, k, 1)", "c = LocusEquation(M, P)"],
           [mv("R", 3, 0), mv("B", 1, 3), mv("O", -1, 0)])
cases.case("conchoid", ["O = (0, 0)", "A = (1, -2)", "B = (1, 2)", "R = (2, 0)",
                        "g = Line(A, B)", "P = Point(g)", "h = Line(O, P)", "s = Segment(O, R)",
                        "k = Circle(P, s)", "M = Intersect(h, k, 1)", "c = LocusEquation(M, P)"],
           [mv("R", 3, 0), mv("B", 1, 3), mv("O", -1, 0)])
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)", "d = Distance(P, O)",
                      "r = Distance(A, O)", "b = d == r", "c = LocusEquation(b, P)"],
           [mv("P", 3, 0), mv("A", 2, 0), mv("A", 0, 0)])
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)", "d = Distance(P, O)",
                      "r = Distance(A, O)", "b = d == r", "c = LocusEquation(b, P)"],
           [mv("P", 3, 0), mv("P", 0, 3)])

line = ["A = (0, 0)", "B = (4, 0)", "g = Line(A, B)", "P = Point(g)"]
for fixed, edits in (
    (["F = (0.12345, 3)"], [mv("F", 0.12345, 3.0001), mv("F", 0.12345, 3.004),
                           mv("F", 0.12345, 3.027)]),
    (["F = (1/3, 1/7)"], [mv("F", -0.33, -0.14)]),
    (["F = (0.1234567890123456, 0.9876543210987654)"], []),
    (["O = (0, 0)", "K = (2, 0)", "k = Circle(O, K)", "j = Circle(K, O)",
      "F = Intersect(k, j, 1)"], [mv("K", 4, 0)]),
):
    traced = fixed + line + ["M = Midpoint(P, F)"]
    cases.case("midpoint", traced + ["c = LocusEquation(M, P)"], edits)
    cases.case("midpointlocus", traced + ["l = Locus(M, P)", "c = LocusEquation(l)"], edits)
    cases.case("boolean", fixed + ["D = (8, 5)", "P = (2, 1)", "d = Distance(P, F)",
                                  "r = Distance(D, F)", "b = d == r", "c = LocusEquation(b, P)"],
               edits)

cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "k = Circle(O, A)", "P = Point(k)",
                      "d = Distance(P, O)", "r = Distance(P, A)", "b = d == r",
                      "c = LocusEquation(b, P)"], [mv("A", 4, 0), mv("A", 0, 4)])
cases.case("midpoint", line + ["C = (0, 1)", "D = (3, 2)", "h = Line(C, D)", "F = Point(h)",
                               "M = Midpoint(P, F)", "c = LocusEquation(M, P)"],
           [mv("F", 0.12345, 1.1), mv("D", 0, 2), mv("D", 3, 2)])
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)", "d = Distance(P, O)",
                      "r = Distance(A, O)", "b = d == r", "q = d == r",
                      "c = LocusEquation(b, P)"], [mv("P", 3, 0), mv("A", 2, 0), mv("A", 3, 0)])
cases.case("nondegenerate", line[:3] + ["P = Point(g, 0.75)", "C = (1, 3)", "h = Line(A, P)",
                                      "k = Circle(C, P)", "M = Intersect(h, k, 1)",
                                      "c = LocusEquation(M, P)"],
           [mv("B", 0, 0), mv("B", 0, 4), mv("B", 4, 0)])
cases.case("nondegenerate", ["O = (0, 0)", "A = (0, 3)", "k = Circle(O, A)",
                             "P = Point(k, 0.5)", "C = (2, 1)", "h = Line(A, P)",
                             "n = PerpendicularLine(C, h)", "M = Intersect(h, n)",
                             "c = LocusEquation(M, P)"],
           [mv("C", 3, 2), mv("C", 2, 1)])

# The prover replaces each distance operand of the Boolean with a segment: an
# existing segment between the same points, otherwise a new one whose length
# is never computed. Later updates of the Boolean read those segments.
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)", "s = Segment(P, O)",
                      "d = Distance(P, O)", "r = Distance(A, O)", "b = d == r",
                      "c = LocusEquation(b, P)"], [mv("P", 3, 0), mv("A", 2, 0), mv("P", 1, 1)])
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)",
                      "b = Distance(P, O) == Distance(A, O)", "c = LocusEquation(b, P)"], [mv("P", 3, 0), mv("A", 2, 0)])
cases.case("boolean", ["O = (0, 0)", "P = (2, 1)", "d = Distance(P, O)", "b = d == 3",
                      "c = LocusEquation(b, P)"], [mv("P", 3, 0), mv("P", 1, 0)])
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)", "s = Segment(P, O)",
                      "t = Segment(A, O)", "b = s == t", "c = LocusEquation(b, P)"],
           [mv("P", 3, 0), mv("A", 2, 0)])
cases.case("boolean", ["O = (0, 0)", "A = (3, 0)", "P = (2, 1)", "d = Distance(P, O)",
                      "r = Distance(P, A)", "b = d < r", "c = LocusEquation(b, P)"],
           [mv("P", 3, 0), mv("A", 2, 0)])

# Classical loci of a point driven along a line or a circle.
circle_driver = ["O = (0, 0)", "R = (3, 0)", "k = Circle(O, R)", "P = Point(k)"]
cases.case("classic", circle_driver + ["F = (1, 1)", "b = PerpendicularBisector(P, F)",
                                       "h = Line(O, P)", "M = Intersect(b, h)",
                                       "c = LocusEquation(M, P)"],
           [mv("F", 2, 0), mv("R", 4, 0), mv("F", 5, 1)])
cases.case("classic", circle_driver + ["F = (5, 1)", "b = PerpendicularBisector(P, F)",
                                       "h = Line(O, P)", "M = Intersect(b, h)",
                                       "c = LocusEquation(M, P)"], [mv("F", 4, -2)])
cases.case("classic", circle_driver + ["A = (5, 2)", "M = Midpoint(A, P)",
                                       "c = LocusEquation(M, P)"], [mv("A", -1, 4)])
cases.case("classic", circle_driver + ["A = (1, 2)", "g = Line(A, P)",
                                       "B = (4, 4)", "n = PerpendicularLine(B, g)",
                                       "M = Intersect(g, n)", "c = LocusEquation(M, P)"],
           [mv("B", 0, 0), mv("A", 3, 0)])
cases.case("classic", ["A = (-2, 0)", "B = (2, 1)", "g = Segment(A, B)", "P = Point(g)",
                       "C = (0, 4)", "M = Midpoint(C, P)", "c = LocusEquation(M, P)"],
           [mv("C", 1, -3)])
cases.case("classic", ["A = (0, -2)", "B = (4, 0)", "g = Line(A, B)", "P = Point(g)",
                       "F = (0, 3)", "h = Line(F, P)", "n = PerpendicularLine(P, h)",
                       "O = (0, 0)", "m = PerpendicularLine(O, n)", "M = Intersect(n, m)",
                       "c = LocusEquation(M, P)"], [mv("F", 1, 2)])
cases.case("classic", circle_driver + ["A = (-3, 0)", "B = (3, 0)", "a = Line(A, P)",
                                       "b = PerpendicularLine(B, a)", "M = Intersect(a, b)",
                                       "c = LocusEquation(M, P)"], [mv("B", 1, 2)])
cases.case("classic", circle_driver + ["Q = (6, 0)", "j = Circle(Q, P)", "h = Line(O, P)",
                                       "M = Intersect(h, j, 1)", "c = LocusEquation(M, P)"],
           [mv("Q", 5, 1)])

cases.case("rejections", line + ["F = (1, 3)", "M = Midpoint(A, F)", "N = Midpoint(P, F)",
                                "d = Distance(N, F)", "r = Distance(A, B)", "b = d == r"],
           [{"action": "reject", "line": source} for source in
            ("c = LocusEquation(M, P)", "c = LocusEquation(M, A)",
             "c = LocusEquation(P, P)", "c = LocusEquation(b, N)")])
cases.case("rejections", ["f(x) = x", "l = SlopeField(f, 5, 0.1, 0, 0, 1, 1)"],
           [{"action": "reject", "line": "c = LocusEquation(l)"}])

# The mover's path: a conic, a circular part or an implicit curve. The
# reference reads the equation of a path it has no symbolic translation for
# from its text.
ELLIPSE = ["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)", "P = Point(k)",
           "Q = (1, 1)"]
cases.case("carrier", ELLIPSE + ["M = Midpoint(P, Q)", "c = LocusEquation(M, P)"],
           [mv("Q", 2, 0)])
cases.case("carrier", ["F = (-2, 0)", "G = (2, 0)", "T = (1.5, 0)", "k = Hyperbola(F, G, T)",
                       "P = Point(k)", "Q = (1, 1)", "M = Midpoint(P, Q)",
                       "c = LocusEquation(M, P)"],
           [mv("Q", 2, 0)])
cases.case("carrier", ["D = (-3, -1)", "E = (3, -1)", "d = Line(D, E)", "F = (0, 1)",
                       "k = Parabola(F, d)", "P = Point(k)", "Q = (0, 2)", "M = Midpoint(P, Q)",
                       "c = LocusEquation(M, P)"],
           [mv("Q", 1, 3)])
cases.case("carrier", ELLIPSE + ["g = Line(F, P)", "n = PerpendicularLine(P, g)", "S = (0, 1)",
                                 "h = Line(S, P)", "M = Intersect(n, h)", "c = LocusEquation(M, P)"], [])
for part in ("CircularArc", "CircularSector"):
    cases.case("carrier", ["O = (0, 0)", "R = (3, 0)", "k = Circle(O, R)", "A = (0, 3)",
                           f"s = {part}(O, R, A)", "P = Point(s)", "Q = (1, 1)",
                           "M = Midpoint(P, Q)", "c = LocusEquation(M, P)"],
               [mv("Q", 2, 0)] if part == "CircularArc" else [])
cases.case("carrier", ["k: x^2 + y^2 = 9", "P = Point(k)", "Q = (1, 1)", "M = Midpoint(P, Q)",
                       "c = LocusEquation(M, P)"],
           [mv("Q", 2, 0)])
for carrier in ("Segment", "Ray"):
    cases.case("carrier", ["A = (-3, -1)", "B = (3, -1)", f"g = {carrier}(A, B)", "P = Point(g)",
                           "F = (2, 3)", "M = Midpoint(P, F)", "c = LocusEquation(M, P)"],
               [mv("F", 1, 1)])

# Rounded coefficients of the conic, the endpoint of a ray, and the other
# circular parts.
for q in ("x^2 / 3 + y^2 + x y / 7 = 1.1", "0.333 x^2 + 2 y^2 = 1.00001", "0.005 x^2 + 2 y^2 = 1"):
    cases.case("carrier", [f"k: {q}", "P = Point(k)", "Q = (1, 1)", "M = Midpoint(P, Q)",
                           "c = LocusEquation(M, P)"], [])
for f, g, t in (("(-2, 0)", "(1, 1)", "(0, 2)"), ("(-2.1, 0.3)", "(2.2, 0.7)", "(0.1, 1.9)")):
    cases.case("carrier", [f"F = {f}", f"G = {g}", f"T = {t}", "k = Ellipse(F, G, T)",
                           "P = Point(k)", "Q = (1, 1)", "M = Midpoint(P, Q)",
                           "c = LocusEquation(M, P)"], [mv("Q", 2, 0), mv("T", 0.5, 2.5)])
for carrier in ("Ray", "Line", "Segment"):
    cases.case("carrier", ["A = (-3, -1)", "B = (3, -1)", f"g = {carrier}(A, B)", "P = Point(g)",
                           "F = (0, 2)", "h = Line(A, P)", "n = PerpendicularLine(P, h)",
                           "m = Line(F, P)", "q = PerpendicularLine(F, m)", "M = Intersect(n, q)",
                           "c = LocusEquation(M, P)"], [])
for part in ("CircumcircularArc(R, A, O)", "Semicircle(R, A)"):
    cases.case("carrier", ["O = (0, 0)", "R = (3, 0)", "A = (0, 3)", f"s = {part}", "P = Point(s)",
                           "Q = (1, 1)", "M = Midpoint(P, Q)", "c = LocusEquation(M, P)"],
               [mv("Q", 2, 0)])

# A labelled pair of outputs excludes no shared point, also from an indexed
# one; two indexed outputs of one system differ from each other.
SHARED = ["O = (0, 0)", "R = (3, 0)", "k = Circle(O, R)", "P = Point(k)", "Q = (6, 0)",
          "j = Circle(Q, P)", "h = Line(O, P)"]
for outputs in (["M = Intersect(h, j)", "N = Intersect(h, j, 1)"],
                ["N = Intersect(h, j, 1)", "M = Intersect(h, j)"],
                ["S = Intersect(h, j, 1)", "N = Midpoint(S, Q)"],
                ["N = Intersect(h, j, 2)"]):
    cases.case("outputs", SHARED + outputs + ["c = LocusEquation(N, P)"], [])
PAIR = ["A = (-4, 3)", "B = (4, 3)", "g = Line(A, B)", "P = Point(g)", "O = (0, 0)",
        "R = (3, 0)", "k = Circle(O, R)", "Q = (0, 1)", "h = Line(Q, P)",
        "N = Intersect(h, k, 1)"]
cases.case("outputs", PAIR + ["c = LocusEquation(N, P)"], [])
cases.case("outputs", PAIR + ["S = Intersect(h, k, 2)", "M = Midpoint(N, S)",
                              "c = LocusEquation(M, P)"], [mv("Q", 1, 0)])

# A line from the mover to a point its circular path is drawn through excludes
# that point; the end of a circular arc is no such point.
for part in ("CircularArc(O, R, A)", "CircularArc(O, A, R)", "Semicircle(R, A)", "Semicircle(A, R)",
             "CircumcircularArc(R, A, B)", "CircumcircularArc(A, R, B)",
             "CircumcircularArc(A, B, R)"):
    cases.case("partpoint", ["O = (0, 0)", "R = (3, 0)", "A = (0, 3)", "B = (-3, 0)", f"s = {part}",
                             "P = Point(s, 0.3)", "h = Line(R, P)", "n = PerpendicularLine(R, h)",
                             "m = Line(O, P)", "M = Intersect(n, m)", "c = LocusEquation(M, P)"], [])

undo, redo, reload_ggb = {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}
# Operands without a name.
LINE = ["A = (-3, -1)", "B = (3, 1)", "g = Line(A, B)", "P = Point(g)", "Q = (1, 2)", "O = (0, 4)", "l = {1, 2}"]
CIRCLE = ["A = (0, 0)", "B = (2, 0)", "k = Circle(A, B)", "P = Point(k)", "Q = (1, 1)", "O = (0, 4)", "l = {1, 2}"]
for path in (LINE, CIRCLE):
    for operands in ("Midpoint(P, Q), P", "Locus(Midpoint(P, Q), P)", "Midpoint(Midpoint(P, Q), A), P",
                     "Intersect(PerpendicularLine(P, Line(P, Q)), Line(Q, A)), P", "Translate(P, Vector(Q)), P",
                     "Centroid(Polygon(P, Q, O)), P", "Locus(Midpoint(P, Midpoint(Q, O)), P)"):
        cases.case("unnamed", path + [f"c = LocusEquation({operands})"],
                   [mv("Q", 2, 0), {"action": "redefine", "line": "Q = (0, 3)"}, undo, redo, reload_ggb])
    cases.case("unnamed", path + ["m = Length({LocusEquation(Midpoint(P, Q), P), 2})"], [mv("Q", 2, 0), reload_ggb])
SIDES = ["A = (-3, 0)", "B = (3, 0)", "C = (1, 2)", "a = Segment(A, C)", "b = Segment(B, C)"]
for condition in ("a == b", "Distance(A, C) == Distance(B, C)"):
    cases.case("unnamed", SIDES + [f"c = LocusEquation({condition}, C)"], [mv("A", -1, 1), undo, redo, reload_ggb])
for condition in ("Segment(A, C) == Segment(B, C)", "Distance(A, C) == Segment(B, C)", "a == Segment(B, C)"):
    cases.case("unnamed", SIDES + [f"c = LocusEquation({condition}, C)"], [mv("A", -1, 1), undo, redo, reload_ggb])

cases.write()
