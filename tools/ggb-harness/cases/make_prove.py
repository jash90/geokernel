"""Record the symbolic prover: Prove(boolean) and ProveDetails(boolean[, boolean]).

The reference result depends only on the construction and the statement, not
on coordinates, and is kept while points move (the reference recomputes only
when the statement's text changes). The moves check that the kernel keeps it
too, also through degenerate positions.
"""

from caselib import Cases, mv

cases = Cases("prove")


def proof(topic, script, statement, steps=(), details=True, relation=False):
    lines = list(script) + [f"b = {statement}", "p = Prove(b)"]
    if details:
        lines.append("q = ProveDetails(b)")
    if relation:
        lines.append("r = ProveDetails(b, true)")
    cases.case(topic, lines, list(steps))


TRI = ["A = (0, 0)", "B = (5, 1)", "C = (2, 4)"]
QUAD = TRI + ["D = (-1, 3)"]

# Linear constructions: lines, midpoints, perpendiculars, parallels.
cases.topic("linear")
proof("linear", TRI + ["D = Midpoint(A, B)", "E = Midpoint(A, C)", "f = Line(D, E)",
                       "g = Line(B, C)"], "AreParallel(f, g)",
      [mv("A", 1, 1), mv("A", 5, 1), mv("A", 0, 0)])
proof("linear", TRI, "AreCollinear(A, B, C)", [mv("C", 10, 2)])
proof("linear", TRI + ["D = Midpoint(B, C)", "E = Midpoint(A, C)", "F = Midpoint(A, B)",
                       "f = Line(A, D)", "g = Line(B, E)", "h = Line(C, F)"],
      "AreConcurrent(f, g, h)", [mv("C", 10, 2)])
proof("linear", TRI + ["a = Line(B, C)", "d = Line(A, C)", "e = Line(A, B)",
                       "f = PerpendicularLine(A, a)", "g = PerpendicularLine(B, d)",
                       "h = PerpendicularLine(C, e)"], "AreConcurrent(f, g, h)",
      [mv("C", 10, 2), mv("C", 2, 4)])
proof("linear", TRI + ["f = PerpendicularBisector(A, B)", "g = PerpendicularBisector(B, C)",
                       "h = PerpendicularBisector(A, C)"], "AreConcurrent(f, g, h)")
proof("linear", QUAD + ["E = Midpoint(A, B)", "F = Midpoint(B, C)", "G = Midpoint(C, D)",
                        "H = Midpoint(D, A)", "f = Line(E, F)", "g = Line(G, H)"],
      "AreParallel(f, g)", [mv("D", 3, 3)])
proof("linear", TRI + ["a = Line(B, C)", "e = Line(A, B)", "f = Line(A, a)", "g = Line(C, e)",
                       "D = Intersect(f, g)", "M = Midpoint(A, C)"], "AreCollinear(B, D, M)",
      [mv("C", 10, 2)])
proof("linear", TRI + ["a = Line(B, C)", "f = PerpendicularLine(A, a)",
                       "g = PerpendicularLine(B, f)"], "AreParallel(a, g)")
proof("linear", TRI + ["a = Line(B, C)", "f = Line(A, a)", "g = PerpendicularLine(C, f)"],
      "ArePerpendicular(a, g)")
proof("linear", TRI + ["e = Line(A, B)", "d = Line(A, C)"], "ArePerpendicular(e, d)")
proof("linear", TRI + ["e = Line(A, B)", "d = Line(A, C)"], "AreParallel(e, d)")
proof("linear", TRI + ["D = Midpoint(A, B)", "E = Midpoint(B, A)"], "AreEqual(D, E)")
proof("linear", TRI + ["D = Midpoint(A, B)", "E = Midpoint(B, C)"], "AreEqual(D, E)")
proof("linear", TRI + ["D = Midpoint(A, B)"], "AreCollinear(A, D, B)")
proof("linear", TRI + ["D = Midpoint(A, B)", "E = Midpoint(A, D)", "F = Midpoint(D, B)",
                       "G = Midpoint(E, F)"], "AreEqual(G, D)")
proof("linear", TRI + ["e = Line(A, B)", "P = Point(e)", "M = Midpoint(A, P)"],
      "AreCollinear(B, M, P)", [mv("A", 2, 4)])
proof("linear", TRI + ["e = Segment(A, B)", "P = Point(e)"], "AreCollinear(A, B, P)")
proof("linear", TRI + ["e = Line(A, B)", "P = Point(e)"], "AreCollinear(A, C, P)")
proof("linear", TRI + ["D = Midpoint(A, B)", "E = Midpoint(A, C)", "F = Midpoint(B, C)",
                       "f = Line(D, E)", "g = Line(E, F)", "h = Line(D, F)"],
      "AreConcurrent(f, g, h)")
proof("linear", TRI + ["a = Line(B, C)", "f = PerpendicularLine(A, a)", "H = Intersect(f, a)",
                       "e = Line(A, H)"], "ArePerpendicular(e, a)")
proof("linear", TRI + ["a = Line(B, C)", "e = Line(A, B)", "f = Line(C, e)", "g = Line(A, a)"],
      "AreParallel(f, e)")
proof("linear", TRI + ["e = Line(A, B)", "f = Line(B, A)"], "AreEqual(e, f)")
proof("linear", TRI + ["e = Line(A, B)", "f = Line(A, C)"], "AreEqual(e, f)")
proof("linear", QUAD + ["E = Midpoint(A, C)", "F = Midpoint(B, D)", "G = Midpoint(A, B)",
                        "H = Midpoint(C, D)", "M = Midpoint(E, F)"], "AreCollinear(M, G, H)")
proof("linear", QUAD + ["f = Line(A, B)", "g = Line(C, D)", "E = Intersect(f, g)",
                        "h = Line(A, C)", "k = Line(B, D)", "F = Intersect(h, k)",
                        "M = Midpoint(A, D)"], "AreCollinear(E, F, M)")
proof("linear", TRI + ["D = Midpoint(A, B)", "G = Midpoint(D, C)"], "AreCollinear(A, B, G)")

# Circles through a point, through three points, and points on them.
cases.topic("circle")
proof("circle", TRI + ["c = Circle(A, B, C)", "P = Point(c)"], "AreConcyclic(A, B, C, P)")
proof("circle", QUAD, "AreConcyclic(A, B, C, D)")
proof("circle", ["A = (0, 0)", "B = (4, 2)", "M = Midpoint(A, B)", "c = Circle(M, A)",
                 "P = Point(c, 0.25)", "f = Line(A, P)", "g = Line(B, P)"], "ArePerpendicular(f, g)",
      [mv("B", 0, 4)])
proof("circle", ["O = (0, 0)", "A = (3, 1)", "c = Circle(O, A)", "P = Point(c)",
                 "f = PerpendicularBisector(A, P)", "M = Midpoint(A, P)", "g = Line(O, M)"],
      "AreEqual(f, g)")
proof("circle", ["O = (0, 0)", "A = (3, 1)", "c = Circle(O, A)", "P = Point(c)",
                 "Q = Point(c)"], "AreCollinear(O, P, Q)")
proof("circle", TRI + ["c = Circle(A, B, C)", "f = PerpendicularBisector(A, B)",
                       "g = PerpendicularBisector(B, C)", "O = Intersect(f, g)", "d = Circle(O, A)"],
      "AreEqual(c, d)")
proof("circle", TRI + ["c = Circle(A, B)", "d = Circle(A, B)"], "AreEqual(c, d)")
proof("circle", TRI + ["c = Circle(A, B)", "P = Point(c)", "M = Midpoint(B, P)",
                       "f = Line(A, M)", "g = Line(B, P)"], "ArePerpendicular(f, g)")
proof("circle", TRI + ["c = Circle(A, B)", "P = Point(c)", "M = Midpoint(B, P)",
                       "f = Line(A, M)", "g = Line(B, P)"], "AreParallel(f, g)")

# Statements without a construction, constants and unsupported objects.
cases.topic("special")
cases.case("special", ["p = Prove(true)", "q = ProveDetails(true)"], [])
cases.case("special", ["p = Prove(false)", "q = ProveDetails(false)"], [])
cases.case("special", ["b = true", "p = Prove(b)", "q = ProveDetails(b)"], [])
proof("special", ["A = (1, 2)", "O = (0, 0)", "P = Point(xAxis)"], "AreCollinear(A, P, O)")
proof("special", TRI + ["f = Line(A, xAxis)", "g = Line(B, xAxis)"], "AreParallel(f, g)")

# The relation-tool form of ProveDetails.
cases.topic("relation")
proof("relation", TRI + ["D = Midpoint(A, B)", "E = Midpoint(A, C)", "f = Line(D, E)",
                         "g = Line(B, C)"], "AreParallel(f, g)", relation=True)
proof("relation", ["A = (0, 0)", "B = (4, 2)", "M = Midpoint(A, B)", "c = Circle(M, A)",
                   "P = Point(c, 0.25)", "f = Line(A, P)", "g = Line(B, P)"],
      "ArePerpendicular(f, g)", relation=True)
proof("relation", TRI, "AreCollinear(A, B, C)", relation=True)
# Labels with indices, as the sentences render them, and a triangle condition.
proof("relation", ["A_1 = (0, 0)", "B_{12} = (5, 1)", "C = (2, 4)", "D = Midpoint(A_1, B_{12})",
                   "E = Midpoint(A_1, C)", "f = Line(D, E)", "g = Line(B_{12}, C)"],
      "AreParallel(f, g)", relation=True)
proof("relation", ["A_1 = (0, 0)", "B_{12} = (5, 1)", "C = (2, 4)", "D = Midpoint(B_{12}, C)",
                   "E = Midpoint(A_1, C)", "f = Line(A_1, D)", "g = Line(B_{12}, E)",
                   "G = Intersect(f, g)", "a = Line(B_{12}, C)", "d = Line(A_1, C)",
                   "k = PerpendicularLine(A_1, a)", "l = PerpendicularLine(B_{12}, d)",
                   "H = Intersect(k, l)", "m = PerpendicularBisector(A_1, B_{12})",
                   "n = PerpendicularBisector(B_{12}, C)", "O = Intersect(m, n)"],
      "AreCollinear(G, H, O)", relation=True)

# Intersections of a line and a circle, and of two circles.
cases.topic("intersect")
proof("intersect", ["O = (0, 0)", "A = (3, 1)", "B = (1, 4)", "c = Circle(O, A)",
                    "g = Line(O, B)", "P = Intersect(g, c, 1)", "Q = Intersect(g, c, 2)",
                    "M = Midpoint(P, Q)"], "AreEqual(M, O)", [mv("B", 0, 0), mv("B", 1, 4)])
proof("intersect", ["A = (0, 0)", "B = (4, 2)", "C = (1, 3)", "M = Midpoint(A, B)",
                    "c = Circle(M, A)", "g = Line(A, C)", "P = Intersect(g, c, 1)",
                    "h = Line(P, B)"], "ArePerpendicular(g, h)", [mv("C", 3, -1)])
proof("intersect", ["A = (0, 0)", "B = (4, 1)", "c = Circle(A, B)", "d = Circle(B, A)",
                    "C = Intersect(c, d, 1)", "M = Midpoint(A, B)", "f = Line(C, M)",
                    "g = Line(A, B)"], "ArePerpendicular(f, g)", [mv("B", 0, 0), mv("B", 4, 1)])
proof("intersect", ["A = (0, 0)", "B = (4, 1)", "c = Circle(A, B)", "d = Circle(B, A)",
                    "C = Intersect(c, d, 1)", "D = Intersect(c, d, 2)", "f = Line(C, D)",
                    "g = Line(A, B)"], "ArePerpendicular(f, g)")
proof("intersect", ["A = (0, 0)", "B = (4, 1)", "C = (1, 3)", "c = Circle(A, B)",
                    "d = Circle(C, B)", "P = Intersect(c, d, 1)", "M = Midpoint(B, P)"],
      "AreCollinear(A, C, M)", [mv("C", 8, 2)])
proof("intersect", ["A = (0, 0)", "B = (4, 1)", "C = (1, 3)", "c = Circle(A, B)",
                    "g = Line(B, C)", "P = Intersect(g, c, 1)"], "AreCollinear(P, A, C)")
proof("intersect", ["O = (0, 0)", "A = (3, 1)", "c = Circle(O, A)", "g = Line(O, A)",
                    "P = Intersect(g, c, 1)", "M = Midpoint(A, P)"], "AreEqual(M, O)")
proof("intersect", ["O = (0, 0)", "A = (3, 1)", "B = (1, 4)", "C = (-2, 1)", "c = Circle(O, A)",
                    "g = Line(B, C)", "P = Intersect(g, c, 1)", "Q = Intersect(g, c, 2)",
                    "M = Midpoint(P, Q)", "h = Line(O, M)"], "ArePerpendicular(g, h)")
proof("intersect", ["O = (0, 0)", "A = (3, 1)", "B = (1, 4)", "C = (-2, 1)", "c = Circle(O, A)",
                    "g = Line(B, C)", "P = Intersect(g, c, 1)", "M = Midpoint(B, C)",
                    "h = Line(O, M)"], "ArePerpendicular(g, h)")
proof("intersect", ["A = (0, 0)", "B = (4, 1)", "C = (1, 3)", "c = Circle(A, B, C)",
                    "g = Line(A, C)", "D = (5, 5)", "h = Line(B, D)", "P = Intersect(g, c, 1)",
                    "Q = Intersect(h, c, 1)"], "AreConcyclic(A, B, P, Q)")
proof("intersect", ["A = (0, 0)", "B = (4, 1)", "C = (1, 3)", "c = Circle(A, B)",
                    "d = Circle(B, C)", "P = Intersect(c, d, 1)", "Q = Intersect(c, d, 2)",
                    "f = Line(P, Q)", "g = Line(A, B)"], "ArePerpendicular(f, g)")

# Statements whose conditions involve more points.
cases.topic("conditions")
proof("conditions", QUAD + ["f = Line(A, B)", "g = Line(C, D)", "E = Intersect(f, g)"],
      "AreCollinear(A, B, E)", [mv("D", 4, 5), mv("D", -1, 3)])
proof("conditions", QUAD + ["f = Line(A, B)", "g = Line(C, D)", "E = Intersect(f, g)",
                            "h = Line(A, C)", "k = Line(B, D)", "F = Intersect(h, k)"],
      "AreCollinear(E, F, A)")
proof("conditions", TRI + ["e = Line(A, B)", "P = Point(e)", "Q = Point(e)"],
      "AreCollinear(C, P, Q)")
proof("conditions", TRI + ["e = Line(A, B)", "P = Point(e)", "f = Line(P, C)",
                           "g = PerpendicularLine(C, e)"], "AreParallel(f, g)")
proof("conditions", TRI + ["a = Line(B, C)", "f = PerpendicularLine(A, a)", "H = Intersect(f, a)",
                           "M = Midpoint(B, C)"], "AreEqual(H, M)")
proof("conditions", TRI + ["c = Circle(A, B, C)", "D = Midpoint(A, B)", "E = Midpoint(B, C)",
                           "F = Midpoint(A, C)", "d = Circle(D, E, F)"], "AreConcyclic(D, E, F, A)")
proof("conditions", QUAD + ["E = (4, -2)", "f = Line(A, B)", "g = Line(C, D)",
                            "h = Line(E, f)"], "AreParallel(g, h)")
proof("conditions", QUAD + ["f = Line(A, B)", "g = Line(C, D)", "h = Line(C, f)"],
      "AreEqual(g, h)")
proof("conditions", TRI + ["a = Line(B, C)", "d = Line(A, C)", "f = PerpendicularLine(A, a)",
                           "g = PerpendicularLine(B, d)", "H = Intersect(f, g)", "h = Line(C, H)",
                           "e = Line(A, B)"], "ArePerpendicular(h, e)", [mv("C", 2.5, 3)])
proof("conditions", TRI + ["f = PerpendicularBisector(A, B)", "g = PerpendicularBisector(B, C)",
                           "O = Intersect(f, g)", "M = Midpoint(A, C)", "h = Line(O, M)",
                           "d = Line(A, C)"], "ArePerpendicular(h, d)")
proof("conditions", TRI + ["D = Midpoint(B, C)", "E = Midpoint(A, C)", "f = Line(A, D)",
                           "g = Line(B, E)", "G = Intersect(f, g)", "F = Midpoint(A, B)"],
      "AreCollinear(C, G, F)")
proof("conditions", TRI + ["D = Midpoint(B, C)", "E = Midpoint(A, C)", "f = Line(A, D)",
                           "g = Line(B, E)", "G = Intersect(f, g)", "a = Line(B, C)",
                           "d = Line(A, C)", "k = PerpendicularLine(A, a)",
                           "l = PerpendicularLine(B, d)", "H = Intersect(k, l)",
                           "m = PerpendicularBisector(A, B)", "n = PerpendicularBisector(B, C)",
                           "O = Intersect(m, n)"], "AreCollinear(G, H, O)")
proof("conditions", ["A = (0, 0)", "B = (4, 0)", "e = Line(A, B)", "P = Point(e)",
                     "C = (1, 3)"], "AreCollinear(A, P, C)")

# Points on lines, which keep the second free point free, and two outputs of
# one intersection.
cases.topic("paths")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.2)", "M = Midpoint(P, C)",
                      "N = Midpoint(A, C)", "f = Line(M, N)"], "AreParallel(f, e)")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.3)", "f = Line(P, C)", "g = Line(B, C)",
                      "k = Line(A, f)", "D = Intersect(k, g)"], "AreCollinear(D, B, C)")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.4)", "Q = Point(e, 0.5)",
                      "M = Midpoint(P, Q)"], "AreCollinear(A, M, B)", [mv("B", 0, 0), mv("B", 5, 1)])
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.6)", "f = PerpendicularLine(P, e)",
                      "g = PerpendicularLine(C, e)"], "AreParallel(f, g)")
proof("paths", TRI + ["D = (4, 5)", "c = Circle(A, B)", "d = Circle(C, D)",
                      "P = Intersect(c, d, 1)", "Q = Intersect(c, d, 2)", "f = Line(P, Q)",
                      "g = Line(A, C)"], "ArePerpendicular(f, g)")
proof("paths", TRI + ["D = (4, 5)", "c = Circle(A, B)", "g = Line(C, D)",
                      "P = Intersect(g, c, 1)", "Q = Intersect(g, c, 2)", "M = Midpoint(P, Q)",
                      "f = Line(A, M)"], "ArePerpendicular(f, g)")
proof("paths", TRI + ["D = (4, 5)", "c = Circle(A, B)", "g = Line(C, D)",
                      "P = Intersect(g, c, 1)"], "AreCollinear(P, C, D)")
proof("paths", TRI + ["c = Circle(A, B)", "g = Line(A, C)", "P = Intersect(g, c, 1)",
                      "Q = Intersect(g, c, 2)", "M = Midpoint(P, Q)"], "AreEqual(M, A)")
proof("paths", TRI + ["c = Circle(A, B)", "g = Line(A, C)", "P = Intersect(g, c, 1)",
                      "M = Midpoint(P, B)", "h = Line(A, M)", "k = Line(P, B)"],
      "ArePerpendicular(h, k)")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.2)", "Q = Point(e, 0.3)",
                      "R = Point(e, 0.4)"], "AreCollinear(P, Q, R)")
proof("paths", ["A = (0, 0)", "B = (5, 1)", "f = PerpendicularBisector(A, B)",
                "P = Point(f, 0.3)", "c = Circle(P, A)", "d = Circle(P, B)"], "AreEqual(c, d)")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.4)", "f = Line(A, P)"], "AreEqual(f, e)")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.4)", "Q = Point(e, 0.7)",
                      "f = Line(P, Q)"], "AreEqual(f, e)")
proof("paths", TRI + ["e = Line(A, B)", "P = Point(e, 0.4)", "f = Line(C, P)",
                      "g = Line(C, A)"], "AreEqual(f, g)")
proof("paths", QUAD + ["E = (6, 3)", "f = Line(A, B)", "g = Line(C, D)", "h = Line(E, f)"],
      "AreParallel(g, h)")

# A statement written as an expression: the reference has the CAS rewrite it.
cases.topic("expression")
proof("expression", TRI + ["D = Midpoint(A, B)", "E = Midpoint(B, A)"], "D == E")
# Two objects compared with `==` are congruent (`AlgoAreCongruent`): lines,
# segments by length, circles by radius. A distance operand is replaced by a
# segment, which also rewrites the Boolean itself; the moves show that.
proof("expression", TRI + ["f = Line(A, B)", "g = Line(B, A)"], "f == g")
proof("expression", TRI + ["f = Line(A, B)", "g = Line(A, C)"], "f == g")
proof("expression", TRI + ["f = PerpendicularBisector(A, B)", "P = Point(f)",
                           "s = Segment(P, A)", "t = Segment(P, B)"], "s == t",
      [mv("A", 1, 1), mv("C", 3, 3)])
proof("expression", TRI + ["s = Segment(A, B)", "t = Segment(A, C)"], "s == t",
      [mv("C", 1, 5)])
proof("expression", TRI + ["f = PerpendicularBisector(A, B)", "P = Point(f)",
                           "d = Distance(P, A)", "r = Distance(P, B)"], "d == r",
      [mv("A", 1, 1), mv("C", 3, 3)])
proof("expression", TRI + ["d = Distance(A, B)", "r = Distance(A, C)"], "d == r",
      [mv("C", 1, 5), mv("C", 2, 4)])
proof("expression", TRI + ["s = Segment(A, B)", "d = Distance(A, B)", "r = Distance(B, A)"],
      "d == r", [mv("C", 1, 5), mv("B", 3, 0)])
proof("expression", TRI + ["M = Midpoint(A, B)", "d = Distance(M, A)", "r = Distance(M, B)"],
      "d == r", [mv("A", 1, 1)])
proof("expression", TRI + ["c = Circle(A, B)", "k = Circle(B, A)"], "c == k")
proof("expression", TRI + ["c = Circle(A, B)", "k = Circle(B, C)"], "c == k")
# Arithmetic over segments: the CAS eliminates the segment variables.
proof("expression", TRI + ["M = Midpoint(A, B)", "s = Segment(A, M)", "t = Segment(A, B)"],
      "2s == t")
proof("expression", TRI + ["M = Midpoint(A, B)", "s = Segment(A, M)", "t = Segment(A, B)"],
      "s == 2t")
proof("expression", ["A = (0, 0)", "B = (5, 1)", "f = Line(A, B)",
                     "g = PerpendicularLine(A, f)", "C = Point(g)", "a = Segment(B, C)",
                     "b1 = Segment(A, C)", "c1 = Segment(A, B)"], "a^2 == b1^2 + c1^2")
proof("expression", TRI + ["a = Segment(B, C)", "b1 = Segment(A, C)", "c1 = Segment(A, B)"],
      "a^2 == b1^2 + c1^2")
proof("expression", TRI + ["s = Segment(A, B)"], "s == 3")
# A distance operand of a formula; a second proof sees the rewritten
# Boolean, and a redefinition makes a new one.
cases.case("expression", TRI + ["M = Midpoint(A, B)", "s = Segment(A, M)",
                                "b = Distance(A, B) == 2s", "p = Prove(b)", "p2 = Prove(b)",
                                "q = ProveDetails(b)"],
           [mv("A", 1, 1), {"action": "redefine", "line": "b = Distance(A, B) == 2s"},
            mv("C", 3, 3)])
# A segment made after the Boolean replaces its distance.
cases.case("expression", TRI + ["D = (-1, 3)", "b = Distance(A, B) == Distance(C, D)",
                                "s = Segment(A, B)", "p = Prove(b)"],
           [mv("A", 1, 1), mv("A", 2, 0), mv("D", 4, 4)])
# Formulas whose terms have mixed signs: the elimination squares each length.
ISO = ["A = (0, 0)", "B = (4, 0)", "f = PerpendicularBisector(A, B)", "P = Point(f)",
       "s = Segment(P, A)", "t = Segment(P, B)"]
proof("expression", ISO, "s + t == 0", relation=True)
proof("expression", ISO, "s - t == 0")
proof("expression", ISO, "s == -t")
proof("expression", TRI + ["s = Segment(A, B)", "t = Segment(B, C)", "u = Segment(A, C)"],
      "s - t == u")
proof("expression", TRI + ["s = Segment(A, B)", "t = Segment(B, C)", "u = Segment(A, C)"],
      "s + t == u")
# Rays, lines and segments compared with ==.
proof("expression", TRI + ["f = Ray(A, B)", "g = Ray(B, A)"], "f == g")
proof("expression", TRI + ["f = Ray(A, B)", "g = Line(A, B)"], "f == g")
proof("expression", TRI + ["f = Segment(A, B)", "g = Line(A, B)"], "f == g")
proof("expression", TRI + ["M = Midpoint(A, B)", "f = Ray(A, M)", "g = Ray(A, B)"], "f == g")

# Points on a circle that lie on a line through them, a list named like the
# command, and circles of radius zero.
cases.topic("review")
proof("review", ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "P = Point(c, 0.25)",
                 "g = Line(O, P)", "Q = Intersect(g, c, 2)"], "AreEqual(P, Q)")
proof("review", ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "P = Point(c, 0.25)",
                 "g = Line(O, P)", "Q = Intersect(g, c, 1)", "M = Midpoint(P, Q)"],
      "AreEqual(M, O)")
proof("review", ["A = (0, 0)", "B = (0, 0)", "c = Circle(A, B)", "d = Circle(A, B)"],
      "AreEqual(c, d)", [mv("B", 1, 0)])
proof("review", ["A = (0, 0)", "B = (2, 1)", "c = Circle(A, B)", "d = Circle(A, B)"],
      "AreEqual(c, d)", [mv("B", 0, 0)])
cases.case("review", ["Prove = {2, 3}", "n = Prove(1)"], [])
proof("review", ["O = (0, 0)", "A = (3, 1)", "B = (1, 4)", "c = Circle(O, A)",
                 "g = Line(A, B)", "P = Intersect(g, c)", "M = Midpoint(P_{1}, P_{2})",
                 "f = Line(O, M)"], "ArePerpendicular(f, g)")
proof("review", ["A = (0, 0)", "B = (4, 0)", "g = Line(A, B)", "P = Point(g, 0.25)",
                 "c = Circle(A, P)", "Q = Intersect(g, c, 2)"], "AreEqual(P, Q)")
proof("review", ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "P = Point(c, 0.25)",
                 "d = Circle(A, P)", "Q = Intersect(c, d, 2)"], "AreEqual(P, Q)")
proof("review", ["A = (0, 0)", "B = (4, 1)", "CZ = (1, 3)", "Ca = (3, -2)",
                 "f = PerpendicularBisector(A, B)", "g = PerpendicularBisector(B, CZ)",
                 "h = PerpendicularBisector(B, Ca)", "O = Intersect(f, g)", "R = Intersect(f, h)",
                 "M = Midpoint(A, B)"], "AreCollinear(O, R, M)")

cases.topic("incidence")
proof("incidence", ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)",
                    "g = Line(O, A)", "P = Intersect(g, c)", "M = Midpoint(P_{1}, P_{2})"],
      "AreEqual(M, O)")
proof("incidence", ["A = (0, 0)", "B = (4, 1)", "C = (1, 3)", "c = Circle(A, B)",
                    "d = Circle(C, B)", "P = Intersect(c, d)", "f = Line(P_{1}, P_{2})",
                    "g = Line(A, C)"], "ArePerpendicular(f, g)")
proof("incidence", ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "g = Line(O, A)",
                    "P = Intersect(g, c)", "Q = Intersect(g, c, 1)", "M = Midpoint(A, Q)"],
      "AreEqual(M, O)")
proof("incidence", ["A = (0, 0)", "B = (4, 0)", "C = (2, 4)", "D = (2, 3)",
                    "c = Circle(A, B, C)", "d = Circle(A, B, D)", "P = Intersect(c, d, 1)"],
      "AreEqual(A, P)")

proof("incidence", ["A = (0, 0)", "r = 2", "k = Circle(A, r)", "B = (2, 0)",
                    "l = Line(A, B)", "P = Intersect(l, k)", "M = Midpoint(P_{1}, P_{2})"],
      "AreEqual(M, A)")
DIAMETER = ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "g = Line(O, A)"]
INDEXED_DIAMETER = DIAMETER + ["Q = Intersect(g, c, 1)"]
MIDPOINT_PROOF = ["M = Midpoint(A, Q)", "b = AreEqual(M, O)",
                  "p = Prove(b)", "q = ProveDetails(b)"]
cases.case("incidence", INDEXED_DIAMETER + MIDPOINT_PROOF
           + ["P = Intersect(g, c)", "q_{2} = ProveDetails(b)"], [])
cases.case("incidence", INDEXED_DIAMETER + ["b = AreEqual(A, Q)", "p = Prove(b)",
                                           "P = Intersect(g, c)", "p_{2} = Prove(b)"], [])
proof("incidence", DIAMETER + ["P = Intersect(g, c)", "R = Intersect(g, c, 1)"],
      "AreCollinear(P_{1}, P_{2}, R)")

for carrier in ("Segment", "Ray"):
    proof("incidence", ["A = (-4, 0)", "B = (4, 0)", "O = Midpoint(A, B)", "C = (0, 2)",
                        "k = Circle(O, C)", f"s = {carrier}(A, B)",
                        "P = Intersect(s, k, 1)", "Q = Intersect(s, k, 2)",
                        "M = Midpoint(P, Q)"], "AreEqual(M, O)")

# A labelled pair can share the hidden helper of an earlier indexed output.
cases.topic("peer")
cases.case("peer", INDEXED_DIAMETER + [
    "b = AreEqual(A, Q)", "p = Prove(b)", "S = Intersect(g, c)",
    "b_{2} = AreCollinear(O, A, S_{1})", "p_{2} = Prove(b_{2})",
    "R = Intersect(g, c, 2)", "b_{3} = AreEqual(Q, R)",
    "p_{3} = Prove(b_{3})", "q_{3} = ProveDetails(b_{3})",
], [])

# The symbolic incidence uses the supporting line of each carrier.
cases.topic("parabola")
PARABOLA = ["D = (-3, -1)", "E = (3, -1)", "d = Line(D, E)",
            "F = (0, 1)", "k = Parabola(F, d)", "A = (-4, 1)", "B = (4, 1)"]
for carrier in ("Line", "Segment", "Ray"):
    proof("parabola", PARABOLA + [f"s = {carrier}(A, B)", "P = Intersect(s, k, 1)"],
          "AreCollinear(A, B, P)")
proof("parabola", PARABOLA + ["s = Line(A, B)", "P = Intersect(s, k, 1)",
                              "h = PerpendicularLine(P, d)", "H = Intersect(h, d)",
                              "u = Segment(P, F)", "v = Segment(P, H)"],
      "u == v", details=False)

def add(line):
    return {"action": "add", "line": line}


def redefine(line):
    return {"action": "redefine", "line": line}


cases.case("replay", INDEXED_DIAMETER + ["b = A == Q", "p = Prove(b)"], [
    redefine("b = false"), add("S = Intersect(g, c)"), add("p_2 = Prove(AreEqual(A, Q))"),
    add("q_2 = ProveDetails(AreEqual(A, Q))"),
])
cases.case("replay", [
    "O = (0, 0)", "B = (4, 0)", "g = Line(O, B)", "A = Point(g, 0.25)",
    "c = Circle(O, A)", "Q = Intersect(g, c, 1)", "p = Prove(AreEqual(A, Q))",
    "S = Intersect(g, c)", "U = (0, 4)", "h = Line(O, U)",
], [redefine("B = Point(h, 0.5)"), add("p_2 = Prove(AreEqual(A, Q))")])

# An unaffected proof also runs before the pair is labelled in a full replay.
cases.case("replay", INDEXED_DIAMETER + [
    "b = A == Q", "p = Prove(b)", "r = Prove(AreEqual(A, Q))",
], [
    redefine("b = false"), add("S = Intersect(g, c)"), add("p_2 = Prove(AreEqual(A, Q))"),
])

proof("selector", PARABOLA + ["s = Line(A, B)", "P = Intersect(s, k, A)"],
      "AreCollinear(A, B, P)")
proof("selector", PARABOLA + ["s = Line(A, B)", "n = 1", "P = Intersect(s, k, n)"],
      "AreCollinear(A, B, P)")
proof("paraboladrag", PARABOLA + ["s = Line(A, B)", "P = Intersect(s, k, 1)"],
      "AreCollinear(A, B, P)", [
          mv("F", 0, -1), add("p_2 = Prove(b)"), add("q_2 = ProveDetails(b)"),
      ])

for conic, point in (("Ellipse", "(0, 2)"), ("Hyperbola", "(1.5, 0)")):
    proof("focalconic", ["F = (-2, 0)", "G = (2, 0)", f"T = {point}",
                         f"k = {conic}(F, G, T)", "A = (-4, 1)", "B = (4, 1)",
                         "s = Line(A, B)", "P = Intersect(s, k, 1)"],
          "AreCollinear(A, B, P)")

# Redefinitions exercised between construction steps.
LEAF_REPLAY = INDEXED_DIAMETER + ["b = A == Q", "p = Prove(b)", "unused = 1"]
LEAF_EDIT = [redefine("unused = x(A)"), add("S = Intersect(g, c)"),
             add("p_2 = Prove(AreEqual(A, Q))")]
cases.case("leafreplay", LEAF_REPLAY, LEAF_EDIT)
# Separate helpers remain live across a childless replacement.
diameters = [
    line for i in range(1, 9) for line in [
        f"O_{i} = (0, 0)", f"A_{i} = (4, 0)", f"c_{i} = Circle(O_{i}, A_{i})",
        f"g_{i} = Line(O_{i}, A_{i})", f"Q_{i} = Intersect(g_{i}, c_{i}, 1)",
        f"p_{i} = Prove(AreEqual(A_{i}, Q_{i}))",
    ]
]
cases.case("cacheleaf", diameters + ["unused = 1"], [
    redefine("unused = x(A_1)"), add("S = Intersect(g_8, c_8)"),
    add("fresh = Prove(AreEqual(A_8, Q_8))"),
])
cases.case("dependencyreplay", INDEXED_DIAMETER + [
    "M = Midpoint(A, Q)", "B = (3, 5)", "r = Prove(AreCollinear(O, M, B))",
    "S = Intersect(g, c)", "U = (1, 2)", "V = (4, 3)", "h = Line(U, V)",
], [redefine("B = Point(h, 0.25)"), add("p_2 = Prove(AreEqual(A, Q))")])
RADIUS_CIRCLE = [
    "O = (0, 0)", "A = (-3, 0)", "B = (3, 0)", "n = 2", "c = Circle(O, n)",
    "Q = Intersect(Line(A, B), c, 1)", "b = A == B", "p = Prove(b)",
]
REBUILD_RADIUS = [
    redefine("n = -1"), redefine("b = false"),
    add("p_2 = Prove(AreCollinear(A, B, Q))"),
]
cases.case("rebuiltcircle", RADIUS_CIRCLE, REBUILD_RADIUS)
proof("conditionalselector",
      PARABOLA + ["s = Line(A, B)", "n = If(x(B) > 0, 1, 2)", "P = Intersect(s, k, n)"],
      "AreCollinear(A, B, P)")

THROUGH_CIRCLE = [
    "O = (0, 0)", "A = (-3, 0)", "B = (3, 0)", "C = (1, 0)", "D = (1, 2)",
    "g = Line(A, B)", "h = Line(C, D)", "H = Intersect(g, h)", "c = Circle(O, H)",
    "Q = Intersect(Line(A, B), c, 1)", "b = A == B", "p = Prove(b)",
]
cases.case("rebuiltthrough", THROUGH_CIRCLE, [
    redefine("D = (2, 0)"), redefine("b = false"),
    add("p_2 = Prove(AreCollinear(A, B, Q))"),
])
cases.case("rebuiltthrough", THROUGH_CIRCLE + ["R = Intersect(Line(A, Q), c, 1)"], [
    redefine("D = (2, 0)"), redefine("b = false"),
    add("p_2 = Prove(AreCollinear(A, Q, R))"),
])

cases.case("retainedradius", RADIUS_CIRCLE, [
    redefine("n = -1"), add("unused = 1"), redefine("unused = x(A)"),
    add("p_2 = Prove(AreCollinear(A, B, Q))"),
])
proof("wrappedselector",
      PARABOLA + ["s = Line(A, B)", "n = If(x(B) > 0, 1, 2) + 0", "P = Intersect(s, k, n)"],
      "AreCollinear(A, B, P)")
cases.case("rebuiltdetails", RADIUS_CIRCLE, REBUILD_RADIUS + [
    add("q_2 = ProveDetails(AreCollinear(A, B, Q))"),
])


cases.case("identicalthrough", THROUGH_CIRCLE, [
    redefine("D = (2, 0)"), redefine("h = Line(C, D)"),
    add("p_2 = Prove(AreCollinear(A, B, Q))"),
])
for line in ("g", "Line(A, B)"):
    cases.case("typedrecovery", [
        entry.replace("Intersect(Line(A, B), c", f"Intersect({line}, c") for entry in THROUGH_CIRCLE
    ], [
        redefine("D = (2, 0)"), redefine("b = false"),
        add("p_2 = Prove(AreCollinear(A, B, Q))"),
        redefine("D = (1, 2)"), add("p_3 = Prove(AreCollinear(A, B, Q))"),
    ])
cases.case("zeroradiusdetails", [
    "O = (0, 0)", "H = (0, 0)", "A = (-3, 0)", "B = (3, 0)", "c = Circle(O, H)",
    "Q = Intersect(Line(A, B), c, 1)", "q = ProveDetails(AreCollinear(A, B, Q))",
], [])
proof("namedpointselector", PARABOLA + [
    "s = Line(A, B)", "U = If(x(B) > 0, (1, 0), (2, 0))", "n = x(U)", "P = Intersect(s, k, n)",
], "AreCollinear(A, B, P)")

for line in ("g", "Line(A, B)"):
    cases.case("recoveryundo", [
        entry.replace("Intersect(Line(A, B), c", f"Intersect({line}, c") for entry in THROUGH_CIRCLE
    ], [
        redefine("D = (2, 0)"), redefine("b = false"),
        add("p_2 = Prove(AreCollinear(A, B, Q))"),
        redefine("D = (1, 2)"), add("p_3 = Prove(AreCollinear(A, B, Q))"),
        mv("D", 1, 3), {"action": "undo"},
    ])

# A conic of another type than ellipse or hyperbola leaves the proof unknown.
for conic, point in (("Ellipse", "(-1, 0)"), ("Hyperbola", "(0, 3)")):
    proof("focalconic", ["F = (-2, 0)", "G = (2, 0)", f"T = {point}",
                         f"k = {conic}(F, G, T)", "A = (-4, 1)", "B = (4, 1)",
                         "s = Line(A, B)", "P = Intersect(s, k, 1)"],
          "AreCollinear(A, B, P)")
proof("focalconic", ["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)",
                     "A = (-4, 1)", "B = (4, 1)", "s = Line(A, B)", "P = Intersect(s, k, 1)",
                     "Q = Intersect(s, k, 2)", "M = Midpoint(P, Q)"],
      "AreCollinear(A, B, M)")

# Formulas over segments. The side of each term of a condition that is an
# equation of segments follows a hash set, so these have none.
ISOSCELES = ["A = (0, 0)", "B = (4, 0)", "f = PerpendicularBisector(A, B)", "P = Point(f)",
             "s = Segment(P, A)", "t = Segment(P, B)"]
proof("formula", ISOSCELES, "s^2 - t^2 == 0")
MEDIAN = ["A = (0, 0)", "B = (5, 1)", "M = Midpoint(A, B)", "s = Segment(A, M)",
          "t = Segment(A, B)"]
for statement in ("2s - t == 0", "t == 2s", "3t == 6s", "(2s - t) (2s + t) == 0"):
    proof("formula", MEDIAN, statement)
proof("formula", ["A = (0, 0)", "B = (5, 1)", "M = Midpoint(A, B)", "s = Segment(A, M)",
                  "t = Segment(M, B)", "u = Segment(A, B)"], "4 s t == u^2")
TRIANGLE = ["A = (0, 0)", "B = (5, 1)", "C = (2, 4)"]
proof("formula", TRIANGLE + [
    "D = Midpoint(B, C)", "E = Midpoint(A, C)", "f = Line(A, D)", "g = Line(B, E)",
    "G = Intersect(f, g)", "s = Segment(G, D)", "t = Segment(A, G)"], "2s == t")
ALTITUDE = TRIANGLE + [
    "a = Line(B, C)", "h = PerpendicularLine(A, a)", "H = Intersect(h, a)",
    "s = Segment(A, H)", "t = Segment(B, H)", "u = Segment(A, B)", "v = Segment(A, C)",
    "w = Segment(H, C)"]
proof("formula", ALTITUDE, "u^2 == s^2 + t^2")
proof("formula", ALTITUDE, "u^2 - t^2 == v^2 - w^2")
proof("formula", TRIANGLE + [
    "f = Line(A, B)", "g = Line(A, C)", "h = Line(C, f)", "k = Line(B, g)",
    "D = Intersect(h, k)", "s = Segment(A, D)", "t = Segment(B, C)", "u = Segment(A, B)",
    "v = Segment(A, C)"], "s^2 + t^2 == 2u^2 + 2v^2")

# Midpoint and perpendicular bisector of a segment, which have the equations
# of the forms of two points; the sides of a polygon are segments too.
cases.topic("ofsegment")
SEGMENT_MIDLINE = TRI + ["d = Segment(A, B)", "e = Segment(A, C)", "D = Midpoint(d)",
                         "E = Midpoint(e)", "f = Line(D, E)", "g = Line(B, C)"]
proof("ofsegment", SEGMENT_MIDLINE, "AreParallel(f, g)", [mv("A", 1, 1), mv("A", 5, 1)],
      relation=True)
proof("ofsegment", SEGMENT_MIDLINE, "ArePerpendicular(f, g)")
SIDES = ["D = (0, 0)", "E = (5, 1)", "F = (2, 4)", "t = Polygon(D, E, F)", "K = Midpoint(f)",
         "L = Midpoint(d)"]
proof("ofsegment", SIDES + ["h = Line(K, L)"], "AreParallel(h, e)", relation=True)
proof("ofsegment", SIDES + ["h = Line(K, L)"], "AreParallel(h, d)")
SEGMENT_BISECTORS = TRI + ["d = Segment(B, C)", "e = Segment(A, C)", "f = Segment(A, B)",
                           "k = PerpendicularBisector(d)", "l = PerpendicularBisector(e)",
                           "m = PerpendicularBisector(f)"]
proof("ofsegment", SEGMENT_BISECTORS, "AreConcurrent(k, l, m)", [mv("C", 10, 2)], relation=True)
proof("ofsegment", SEGMENT_BISECTORS, "AreParallel(k, l)")
proof("ofsegment", TRI + ["d = Segment(B, C)", "c = Circle(A, B, C)",
                          "k = PerpendicularBisector(d)", "l = PerpendicularBisector(A, B)",
                          "O = Intersect(k, l)", "h = Circle(O, C)"], "AreEqual(c, h)")
proof("ofsegment", TRI + ["d = Segment(B, C)", "M = Midpoint(d)", "N = Midpoint(B, C)"],
      "AreEqual(M, N)")
proof("ofsegment", TRI + ["d = Segment(B, C)", "k = PerpendicularBisector(d)",
                          "l = PerpendicularBisector(B, C)"], "AreEqual(k, l)")
proof("ofsegment", ["D = (0, 0)", "E = (5, 1)", "F = (2, 4)", "t = Polygon(D, E, F)",
                    "k = PerpendicularBisector(f)", "M = Midpoint(f)"], "M ∈ k")

# Quotients and decimals in a formula over segments.
cases.topic("quotient")
HALF = ["A = (0, 0)", "B = (5, 1)", "M = Midpoint(A, B)", "s = Segment(A, M)",
        "t = Segment(A, B)", "u = Segment(M, B)"]
for statement in ("s == t / 2", "s == t / 3", "s == 0.5t", "s == 0.4t", "s / t == 1 / 2",
                  "s / t == 1 / 3", "s / t == 0.5", "s^2 / 2 == t^2", "2s^2 == t^2 / 2",
                  "s^2 == 0.25t^2", "t / s == 2", "(s / t)^2 == 1 / 4", "1 / s == 2 / t",
                  "1 / s + 1 / t == 1 / u", "s == 1.5t / 3", "s == 1 / 2 t", "s == t / 2 / 1",
                  "s / (t - s) == 1", "s / (t - 2s) == 1", "s / 0.5 == t", "s == 0.1t + 0.4t",
                  "s * 1.25 == 0.625t", "s / t == t / s", "2s / t == 1", "s^2 / t == t / 4",
                  "s == t / 2 + 0.001", "t - 0.5s == 1.5s", "0.000001t == 0.000002s",
                  "1 / s + 1 / s == 4 / t", "(t^2 - s^2) / (t - s) == 3s",
                  "(t^2 - 4s^2) / (t - 2s) == 2t", "s^2 / (s t) == 1 / 2",
                  "s / (t^2 / t) == 1 / 2", "s / u + u / s == 2", "t == 1 / (1 / (2s))",
                  "s (1 / t) == 1 / 2", "-s / t == -1 / 2", "-(s / t) == -0.5",
                  "s == 0.12345678901234t", "s == 50% t", "s == t / 3 + t / 6",
                  "s == (1 / 2)^2 t * 2", "s^(-1) == 2t^(-1)", "s / t - 1 / 2 == 0",
                  "s / (t + s) == 1 / 3", "s == t * (3 / 6)", "s == 1E-3 * 500t",
                  "s == 5 * 10^(-1) t", "s == 2^(-1) t", "s == 1234567890123.5t",
                  "s^2 / s^0 == t^2 / 2 / 2 / 1", "(s - u) (t - 2s) == 0",
                  "s / (t (s - u)) == 1 / 2", "(t - 2s)^2 / (t - 2s) == 0"):
    proof("quotient", HALF, statement)
# A denominator that is zero by the text or by the construction.
for statement in ("s / (t - t) == 1", "s == t / 0", "s / (t - 2s) == t / (t - 2s)",
                  "1 / (s - t / 2) == 1", "1 / t == 0", "s / (t (s - u)) == u / (t (s - u))"):
    proof("quotient", HALF, statement)
proof("quotient", ISOSCELES, "s / t == 1")
proof("quotient", ISOSCELES, "s / t == t / s")
proof("quotient", ISOSCELES, "s / 2 == t / 2")
proof("quotient", ISOSCELES, "0.5s == t")
proof("quotient", TRI + ["s = Segment(A, B)", "t = Segment(A, C)", "u = Segment(B, C)"],
      "1 / s + 1 / t == 1 / u")
# Without details: their order follows a hash set, or the kernel does not
# know the conditions of four segments.
PAIRS = TRI + ["D = Midpoint(A, B)", "E = Midpoint(A, C)", "s = Segment(A, D)",
               "t = Segment(A, B)", "u = Segment(A, E)", "v = Segment(A, C)"]
for statement in ("s / t == u / v", "s / t == v / u", "s / u == t / v", "s v / 2 == t u / 2"):
    proof("quotient", PAIRS, statement, details=False)
for statement in ("1 / s + 1 / u == 4 / t", "(s + u) / t == 1", "(s + u) / t == t / (s + u)"):
    proof("quotient", HALF, statement, details=False)

# The operators for parallel and perpendicular objects.
cases.topic("operator")
OPERATOR_MIDLINE = TRI + ["D = Midpoint(A, B)", "E = Midpoint(A, C)"]
proof("operator", OPERATOR_MIDLINE + ["f = Line(D, E)", "g = Line(B, C)"], "f ∥ g",
      [mv("A", 1, 1), mv("A", 5, 1)], relation=True)
proof("operator", OPERATOR_MIDLINE + ["f = Line(D, E)", "g = Line(B, C)"], "f ⟂ g",
      relation=True)
proof("operator", OPERATOR_MIDLINE + ["f = Segment(D, E)", "g = Segment(B, C)"], "f ∥ g")
proof("operator", OPERATOR_MIDLINE + ["f = Segment(D, E)", "g = Segment(B, C)"], "f ⟂ g")
proof("operator", OPERATOR_MIDLINE + ["f = Ray(D, E)", "g = Ray(B, C)"], "f ∥ g")
proof("operator", OPERATOR_MIDLINE + ["f = Ray(D, E)", "g = Line(B, C)"], "f ∥ g")
proof("operator", OPERATOR_MIDLINE + ["f = Segment(D, E)", "g = Line(A, C)"], "f ∥ g")
proof("operator", TRI + ["f = Line(A, B)", "g = PerpendicularLine(C, f)"], "f ⟂ g",
      relation=True)
proof("operator", TRI + ["f = Line(A, B)", "g = PerpendicularLine(C, f)"], "f ∥ g")
proof("operator", TRI + ["f = Segment(A, B)", "g = PerpendicularBisector(A, B)"], "g ⟂ f")
proof("operator", ["O = (0, 0)", "A = (3, 1)", "B = (1, 4)", "M = Midpoint(A, B)",
                   "c = Circle(M, A)", "P = Point(c)", "f = Line(A, P)", "g = Line(B, P)"],
      "f ⟂ g")
proof("operator", TRI + ["f = Line(A, B)", "g = Line(A, B)"], "f ∥ g")
proof("operator", TRI + ["f = Line(A, B)"], "f ∥ f")
proof("operator", TRI + ["f = Line(A, B)", "g = Line(C, xAxis)"], "f ∥ g")
proof("operator", TRI + ["f = Line(A, B)"], "f ⟂ xAxis")
proof("operator", TRI + ["f = Line(A, B)", "D = Midpoint(A, C)", "E = Midpoint(B, C)"],
      "f ∥ Line(D, E)")
proof("operator", TRI + ["f = Line(A, B)", "g = Line(C, f)"], "Line(A, B) ∥ g")
proof("operator", OPERATOR_MIDLINE + ["s = Segment(D, E)", "t = Segment(B, C)"],
      "Segment(D, E) ∥ t")
# The operator inside the command, and two statements over the same lines.
cases.case("operator", OPERATOR_MIDLINE + [
    "f = Line(D, E)", "g = Line(B, C)", "p = Prove(f ∥ g)", "q = ProveDetails(f ∥ g)",
    "p_{2} = Prove(f ⟂ g)"], [])

# Named numbers in a formula over segments.
cases.topic("number")
for extra, statement in (
        (["d = Distance(A, B)"], "2s == d"),
        (["d = Distance(A, B)"], "2d == 4s"),
        (["d = Distance(A, B)"], "d / 2 == s"),
        (["d = Distance(A, B)", "a = 2s"], "a == d"),
        (["a = 1t"], "2s == a"),
        (["a = 2s"], "t == a"),
        (["a = 2s"], "a == t"),
        (["a = 3s"], "t == a"),
        (["a = 1s"], "t == 2a"),
        (["a = 1s"], "t == a + a"),
        (["a = 1s"], "2a - t == 0"),
        (["a = 1s"], "t == 3a"),
        (["a = 2.5"], "s == a"),
        (["a = 2.5"], "t == 2a"),
        (["a = 2.5"], "t == 2s + a"),
        (["a = 2.5"], "t == 2s a"),
        (["a = 2.5", "c = 2a"], "s == c"),
        (["a = 2s", "c = t + 0"], "a == c"),
        (["a = 2s", "c = t / 1"], "a == c"),
        (["a = 2s", "c = 2a"], "2t == c"),
        (["a = 2s", "c = 2a"], "t + t == 1c"),
        (["a = 2s", "c = 2a"], "t + a == 1c"),
        (["c = 2s", "a = 2c"], "t + t == 1a"),
        (["c = 2s", "a = 2c"], "t + c == 1a"),
        (["a = 1s", "c = 2a", "d = 2c"], "2t == d"),
        (["a = 2s", "c = t / 2"], "a / 2 == c"),
        (["a = s / t"], "a == 1 / 2"),
        (["a = s / t"], "a == 0.5"),
        (["a = s / t"], "2a == 1"),
        (["a = 2 * 3"], "t == 2s + a"),
        (["a = t / 2"], "s == a"),
        (["a = 0.5t"], "s == a"),
        (["d = Distance(A, B)", "a = 2d"], "a == 2t"),
        (["d = Distance(A, B)", "a = 2d"], "a == 4s"),
        (["a = 2Distance(A, B)"], "a == 2t"),
        (["a = Distance(A, B) + 0"], "a == t"),
        ([], "2Distance(A, B) == 4s"),
        (["a = 2.5"], "s / a == t"),
        (["a = 5"], "2s == t + 0a"),
        (["a = Slider(1, 5)"], "s == a"),
        (["a = 2s", "c = a"], "t == c"),
        (["a = 2s"], "a^2 == t^2"),
        (["a = 2s", "c = a + 1"], "c == t + 1"),
        (["a = pi"], "a s == s pi"),
        ([], "Distance(A, B) == 2s"),
        ([], "2s == Distance(B, A)"),
        (["d = Distance(B, A)"], "2s == d")):
    proof("number", HALF + extra, statement)
# Without a segment between the points of the distance.
for extra, statement in (
        (["d = Distance(A, B)"], "2s == d"),
        (["d = Distance(A, B)"], "d == s + u"),
        (["d = Distance(A, B)", "a = 2s"], "a == d"),
        ([], "Distance(A, B) == 2s")):
    proof("number", HALF[:4] + ["u = Segment(M, B)"] + extra, statement)
# The statement stays as it is without a proof, and a later proof reads the
# numbers of its own statement.
cases.case("number", HALF + ["a = 2s", "b = t == a"], [{"action": "redefine", "line": "a = 3s"}])
cases.case("number", HALF + [
    "p = Prove(s == t / 2)", "q = ProveDetails(s == t / 2)", "a = 2s", "p_{2} = Prove(t == a)",
    "a_{2} = 3", "p_{3} = Prove(t == a_{2})"], [])

# The other output of a helper outside the statement: an earlier proof has
# given it variables, which no equation of the later proof binds. There are
# only two outputs, so the choice does not depend on a hash.
cases.topic("outside")
SECANT = ["O = (0, 0)", "A = (4, 0)", "B = (-5, 1)", "C = (6, 2)", "c = Circle(O, A)",
          "g = Line(B, C)", "Q = Intersect(g, c, 1)"]
cases.case("outside", INDEXED_DIAMETER + [
    "b = AreEqual(A, Q)", "p = Prove(b)", "R = Intersect(g, c, 2)",
    "b_{2} = AreCollinear(O, A, R)", "p_{2} = Prove(b_{2})", "q_{2} = ProveDetails(b_{2})",
    "b_{3} = AreEqual(A, R)", "p_{3} = Prove(b_{3})", "q_{3} = ProveDetails(b_{3})",
    "M = Midpoint(A, R)", "b_{4} = AreEqual(M, O)", "p_{4} = Prove(b_{4})",
    "q_{4} = ProveDetails(b_{4})", "b_{5} = AreEqual(O, R)", "p_{5} = Prove(b_{5})",
    "q_{5} = ProveDetails(b_{5})"], [])
cases.case("outside", SECANT + [
    "b = AreCollinear(B, C, Q)", "p = Prove(b)", "R = Intersect(g, c, 2)",
    "b_{2} = AreCollinear(B, C, R)", "p_{2} = Prove(b_{2})", "q_{2} = ProveDetails(b_{2})",
    "b_{3} = AreCollinear(O, A, R)", "p_{3} = Prove(b_{3})", "q_{3} = ProveDetails(b_{3})",
    "M = Midpoint(Q, R)", "h = Line(O, M)", "b_{4} = ArePerpendicular(h, g)",
    "p_{4} = Prove(b_{4})", "q_{4} = ProveDetails(b_{4})"], [])
cases.case("outside", ["A = (0, 0)", "B = (4, 1)", "c = Circle(A, B)", "d = Circle(B, A)",
                       "Q = Intersect(c, d, 1)", "f = Line(A, B)", "M = Midpoint(A, B)",
                       "h = Line(Q, M)", "b = ArePerpendicular(f, h)", "p = Prove(b)",
                       "R = Intersect(c, d, 2)", "k = Line(R, M)",
                       "b_{2} = ArePerpendicular(f, k)", "p_{2} = Prove(b_{2})",
                       "q_{2} = ProveDetails(b_{2})", "b_{3} = AreCollinear(A, B, R)",
                       "p_{3} = Prove(b_{3})", "q_{3} = ProveDetails(b_{3})",
                       "S = Midpoint(Q, R)", "b_{4} = AreEqual(S, M)", "p_{4} = Prove(b_{4})",
                       "q_{4} = ProveDetails(b_{4})"], [])
# The point that the circle was drawn through is excluded.
proof("outside", ["O = (0, 0)", "A = (4, 0)", "C = (-3, 1)", "c = Circle(O, A)", "g = Line(A, C)",
                  "Q = Intersect(g, c, 2)", "D = Midpoint(Q, A)", "h = Line(O, D)"],
      "ArePerpendicular(g, h)")
proof("outside", ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "g = Line(A, O)",
                  "Q = Intersect(g, c, 2)", "D = Midpoint(O, Q)"], "AreCollinear(D, O, A)")
# A second circle or pair of circles in the same place, whose first output
# shares the translation with the excluded one.
TWIN = ["O = (0, 0)", "A = (3, 1)", "B = (1, 4)", "c = Circle(O, A)", "d = Circle(O, A)",
        "g = Line(O, B)", "Q = Intersect(g, c, 1)", "R = Intersect(g, c, 2)",
        "E = Intersect(g, d, 1)"]
TWIN_PROOF = ["b_{2} = AreEqual(E, R)", "p_{2} = Prove(b_{2})", "q_{2} = ProveDetails(b_{2})"]
cases.case("outside", TWIN + TWIN_PROOF, [])
for point in ("Q", "R"):
    cases.case("outside", TWIN + [f"b = AreCollinear(O, B, {point})", "p = Prove(b)"]
               + TWIN_PROOF, [])
TWIN_CIRCLES = ["A = (0, 0)", "B = (4, 1)", "c = Circle(A, B)", "d = Circle(B, A)",
                "k = Circle(A, B)", "l = Circle(B, A)", "Q = Intersect(c, d, 1)",
                "R = Intersect(c, d, 2)", "E = Intersect(k, l, 1)"]
cases.case("outside", TWIN_CIRCLES + TWIN_PROOF, [])
cases.case("outside", TWIN_CIRCLES + ["M = Midpoint(A, B)", "h = Line(M, Q)", "f = Line(A, B)",
                                      "b = ArePerpendicular(f, h)", "p = Prove(b)"]
           + TWIN_PROOF, [])

# Conditions on two lines: the point where two lines through E meet is E
# unless they are the same line.
cases.topic("linecondition")
FOUR = ["A = (0, 0)", "B = (5, 1)", "C = (2, 4)", "D = (-1, 3)", "E = (4, -2)"]


def through_e(first, second, names=("f", "g")):
    return [f"h = {first}(E, {names[0]})", f"k = {second}(E, {names[1]})", "X = Intersect(h, k)"]


for script in (
        FOUR + ["f = Line(A, C)", "g = Line(B, D)"] + through_e("Line", "Line"),
        FOUR + ["f = Line(A, C)", "g = Line(B, D)"] + through_e("Line", "PerpendicularLine"),
        FOUR + ["f = Segment(C, A)", "g = Ray(B, D)"] + through_e("Line", "Line", ("f", "Line(B, D)")),
        FOUR + ["f = Segment(C, A)", "g = Ray(D, B)"]
        + through_e("Line", "PerpendicularLine", ("f", "Line(B, D)")),
        FOUR + ["n = Line(A, C)", "m = Line(B, D)"] + through_e("Line", "Line", ("n", "m")),
        FOUR + through_e("Line", "Line", ("Line(A, C)", "Line(B, D)")),
        FOUR + through_e("Line", "PerpendicularLine", ("Line(A, C)", "Line(B, D)")),
        FOUR + ["n = Line(C, D)", "m = Line(B, E)", "h = Line(A, n)", "k = Line(A, m)",
                "X = Intersect(h, k)", "Y = Midpoint(X, E)", "Z = Midpoint(A, E)"]):
    proof("linecondition", script, "AreEqual(Y, Z)" if "Z = Midpoint(A, E)" in script else "AreEqual(X, E)", relation=True)
# Lines that meet in a corner of a triangle.
CORNER = TRI + ["f = Line(A, C)", "g = Line(B, C)", "h = PerpendicularLine(C, f)",
                "X = Intersect(h, g)"]
proof("linecondition", CORNER, "AreEqual(X, C)", relation=True)
APEX = ["M = Midpoint(A, B)", "h = Line(C, M)", "j = Line(A, B)", "k = PerpendicularLine(C, j)",
        "X = Intersect(h, k)"]
proof("linecondition", TRI + APEX, "AreEqual(X, C)", relation=True)
proof("linecondition", TRI + ["a = Segment(A, C)", "b_{1} = Line(B, C)"] + APEX,
      "AreEqual(X, C)", relation=True)
proof("linecondition", ["C = (2, 4)"] + TRI[:2] + APEX, "AreEqual(X, C)", relation=True)
# Two conditions of one generator.
BOTH = ["f = Line(A, C)", "g = Line(B, D)", "h = Line(E, f)", "k = Line(E, g)",
        "l = PerpendicularLine(E, g)", "X = Intersect(h, k)", "Y = Intersect(h, l)",
        "N = Midpoint(X, Y)"]
proof("linecondition", FOUR + BOTH, "AreEqual(N, E)", relation=True)
proof("linecondition", FOUR + ["n = Line(A, C)", "m = Line(B, D)", "h = Line(E, n)",
                               "k = Line(E, m)", "l = PerpendicularLine(E, m)",
                               "X = Intersect(h, k)", "Y = Intersect(h, l)",
                               "N = Midpoint(X, Y)"], "AreEqual(N, E)")
UNNAMED = FOUR + ["h = Line(E, Line(A, C))", "k = Line(E, Line(B, D))",
                  "l = PerpendicularLine(E, Line(B, D))", "X = Intersect(h, k)",
                  "Y = Intersect(h, l)", "N = Midpoint(X, Y)"]
proof("linecondition", UNNAMED, "AreEqual(N, E)")
# A point on a line keeps the second point free.
proof("linecondition", FOUR + ["j = Line(A, B)", "P = Point(j)", "f = Line(P, C)",
                               "g = Line(D, E)", "h = Line(A, g)", "X = Intersect(h, j)"],
      "AreEqual(X, A)", relation=True)
proof("linecondition", FOUR + ["j = Line(A, B)", "P = Point(j)", "g = Line(D, E)",
                               "h = PerpendicularLine(P, g)", "X = Intersect(h, j)"],
      "AreEqual(X, P)", relation=True)

# Elimination ideals of several generators that share variables.
cases.topic("generators")
FEET = ["f = Line(C, D)", "g = Line(C, E)", "h = PerpendicularLine(A, f)",
        "k = PerpendicularLine(A, g)", "P = Intersect(h, f)", "Q = Intersect(k, g)"]
AC = ["A = (0, 0)", "C = (4, 0)", "D = (5, 3)", "E = (1, 4)"]
proof("generators", ["D = (5, 3)", "E = (1, 4)", "A = (0, 0)", "C = (4, 0)"] + FEET,
      "AreConcyclic(A, C, P, Q)")
proof("generators", ["C = (4, 0)", "D = (5, 3)", "A = (0, 0)", "E = (1, 4)"] + FEET,
      "AreConcyclic(A, C, P, Q)")
proof("generators", TRI + ["f = Line(A, C)", "g = Line(B, C)", "P = Intersect(f, g)"],
      "AreEqual(P, C)")
proof("generators", TRI + ["a = Line(B, C)", "h = PerpendicularLine(A, a)", "H = Intersect(h, a)",
                           "k = Line(A, H)"], "ArePerpendicular(k, a)")
proof("generators", QUAD + ["a = Line(C, D)", "h = PerpendicularLine(A, a)",
                            "H = Intersect(h, a)", "k = PerpendicularLine(B, a)",
                            "K = Intersect(k, a)", "l = Line(A, H)", "m = Line(B, K)"],
      "AreParallel(h, k)")
proof("generators", QUAD + ["a = Line(C, D)", "h = PerpendicularLine(A, a)",
                            "H = Intersect(h, a)"], "AreCollinear(C, D, H)")
proof("generators", QUAD + ["a = Line(C, D)", "h = PerpendicularLine(A, a)",
                            "H = Intersect(h, a)", "M = Midpoint(A, C)", "c = Circle(M, A)"],
      "H ∈ c")
proof("generators", QUAD + ["f = Line(A, C)", "g = Line(A, D)", "h = Line(D, f)",
                            "k = Line(C, g)", "E = Intersect(h, k)", "M = Midpoint(C, D)"],
      "AreCollinear(A, M, E)")

# Formulas over more than three segments, and powers beside other factors.
cases.topic("longformula")
PARALLELOGRAM = TRI + ["f = Line(A, B)", "g = Line(B, C)", "h = Line(C, f)", "k = Line(A, g)",
                       "D = Intersect(h, k)", "s = Segment(A, B)", "t = Segment(B, C)",
                       "u = Segment(C, D)", "v = Segment(D, A)"]
for statement in ("s + t == u + v", "s t == u v", "s + t + u == v", "s^2 + t^2 == u^2 + v^2",
                  "s t == 2u v"):
    proof("longformula", PARALLELOGRAM, statement)
THALES = TRI + ["f = Line(A, B)", "D = Point(f)", "a = Line(B, C)", "h = Line(D, a)",
                "g = Line(A, C)", "E = Intersect(h, g)", "s = Segment(A, D)",
                "t = Segment(A, B)", "u = Segment(A, E)", "v = Segment(A, C)"]
proof("longformula", THALES, "s v == t u")
proof("longformula", THALES, "s / t == u / v")
proof("longformula", THALES, "s t == u v")
CYCLIC = ["O = (0, 0)", "A = (4, 0)", "c = Circle(O, A)", "B = Point(c)", "C = Point(c)",
          "D = Point(c)", "s = Segment(A, B)", "t = Segment(C, D)", "u = Segment(B, C)",
          "v = Segment(A, D)", "w = Segment(A, C)", "j = Segment(B, D)"]
proof("longformula", CYCLIC, "s t + u v == w j")
FREE = QUAD + ["s = Segment(A, B)", "t = Segment(C, D)", "u = Segment(B, C)",
               "v = Segment(A, D)", "w = Segment(A, C)", "j = Segment(B, D)"]
proof("longformula", FREE, "s t + u v == w j")
THREE = ["A = (0, 0)", "B = (4, 0)", "f = PerpendicularBisector(A, B)", "P = Point(f)",
         "s = Segment(P, A)", "t = Segment(P, B)", "u = Segment(A, B)"]
for statement in ("(s - t)^2 (s - u) == 0", "(s - t) (s - u) == 0", "(s - t)^2 == 0",
                  "(s - t)^2 (s + u) == 0", "s u == t u",
                  "s^2 u == s t u"):
    proof("longformula", THREE, statement)
LAST, FIRST = THREE[:4] + [THREE[6]] + THREE[4:6], THREE[:4] + [THREE[5], THREE[6], THREE[4]]
for script in (LAST, FIRST):
    for statement in ("(s - t)^2 (s - u) == 0", "(s - u) (t - s)^2 == 0",
                      "(s - t)^2 (t - u) == 0"):
        proof("longformula", script, statement)
proof("longformula", TRI + ["D = Midpoint(B, C)", "s = Segment(A, B)", "t = Segment(A, C)",
                            "u = Segment(A, D)", "v = Segment(B, D)"],
      "s^2 + t^2 == 2u^2 + 2v^2")

# An ellipse of two foci that are the same point is a circle.
cases.topic("equalfoci")
SECANT_LINE = ["A = (-4, 1)", "B = (4, 1)", "s = Line(A, B)"]
OTHER_PROOF = [{"action": "append", "line": "b_{2} = AreCollinear(A, B, P)"},
               {"action": "append", "line": "p_{2} = Prove(b_{2})"},
               {"action": "append", "line": "q_{2} = ProveDetails(b_{2})"}]
for curve, point in (("Ellipse", "(0, 2)"), ("Hyperbola", "(1.5, 0)")):
    for focus in ("(-2, 0)", "(2, 0)"):
        for index in ("", ", 1"):
            if curve == "Hyperbola" and focus == "(-2, 0)" and not index:
                continue
            name = "P" if index else "P_{1}"
            script = ["F = (-2, 0)", f"G = {focus}", f"T = {point}", f"k = {curve}(F, G, T)"
                      ] + SECANT_LINE + [f"P = Intersect(s, k{index})"]
            proof("equalfoci", script, f"AreCollinear(A, B, {name})",
                  [mv("G", 1, 0), mv("G", -2, 0)] + (OTHER_PROOF if index else []))
for moves in ([mv("G", -2, 0)], [mv("G", -2, 0), mv("G", 2, 0)]):
    cases.case("equalfoci", ["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)"]
               + SECANT_LINE + ["P = Intersect(s, k, 1)"], moves + OTHER_PROOF)
SAME = ["F = (0, 0)", "T = (0, 2)", "k = Ellipse(F, F, T)"] + SECANT_LINE
proof("equalfoci", SAME + ["P = Intersect(s, k, 1)"], "AreCollinear(A, B, P)")
proof("equalfoci", SAME + ["P = Intersect(s, k, 1)", "Q = Intersect(s, k, 2)",
                           "M = Midpoint(P, Q)", "h = Line(F, M)"], "ArePerpendicular(h, s)")
proof("equalfoci", SAME + ["P = Point(k)", "c = Circle(F, T)", "d = Circle(F, P)"],
      "AreEqual(c, d)")
proof("equalfoci", SAME + ["P = Point(k)"], "AreEqual(T, P)")
# The line goes through a point of the circle.
SHARED = ["l = Line(A, T)", "P = Intersect(l, k, 2)"]
proof("equalfoci", SAME + SHARED, "AreCollinear(A, T, P)")
proof("equalfoci", SAME + SHARED, "AreEqual(T, P)")
proof("equalfoci", SAME + ["l = Line(F, T)", "P = Intersect(l, k, 2)", "M = Midpoint(T, P)"],
      "AreEqual(F, M)")
proof("equalfoci", SAME, "T ∈ k")
proof("equalfoci", SAME, "A ∈ k")

# Objects that the reference has no polynomials for either.
cases.topic("nopolynomials")
CIRCLE = ["A = (0, 0)", "B = (5, 1)", "C = (2, 4)", "c = Circle(A, B)"]
for script, true, false in (
        (TRI + ["f: x + y = 3", "g = Line(A, f)"], "AreParallel(f, g)", "ArePerpendicular(f, g)"),
        (TRI + ["f: x + y = 3", "P = Point(f)", "Q = Point(f)", "R = Point(f)"],
         "AreCollinear(P, Q, R)", "AreCollinear(P, Q, A)"),
        (TRI + ["c: x^2 + y^2 = 4", "P = Point(c)", "g = Line(A, B)"],
         "P ∈ c", "AreCollinear(A, B, P)"),
        (TRI + ["c: x^2 + 4 y^2 = 4", "P = Point(c)"], "P ∈ c", "AreCollinear(A, B, P)"),
        (CIRCLE + ["D = Center(c)"], "AreEqual(D, A)", "AreEqual(D, B)"),
        (["A = (0, 0)", "B = (5, 1)", "C = (2, 4)", "c = Circle(A, B, C)", "D = Center(c)",
          "f = PerpendicularBisector(A, B)"], "D ∈ f", "AreEqual(D, B)"),
        (TRI + ["D = Centroid(Polygon(A, B, C))", "M = Midpoint(A, B)"],
         "AreCollinear(C, D, M)", "AreEqual(C, D)"),
        (TRI + ["D = Dilate(A, 2, B)"], "AreCollinear(A, B, D)", "AreCollinear(A, C, D)"),
        (TRI + ["f(x) = x^2", "P = Point(f)", "M = Midpoint(A, P)"],
         "AreCollinear(A, M, P)", "AreCollinear(A, B, P)"),
        (["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)", "D = Focus(k)"],
         "AreCollinear(F, G, D_{1})", "AreEqual(D_{1}, T)"),
        (["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)", "D = Center(k)",
          "M = Midpoint(F, G)"], "AreEqual(D, M)", "AreEqual(D, T)"),
        (["F = (-2, 0)", "G = (2, 0)", "T = (0, 2)", "k = Ellipse(F, G, T)", "S = (0, 1)",
          "c = Circle(S, F)", "P = Intersect(k, c, 1)"], "P ∈ c", "AreEqual(P, T)"),
        (TRI + ["D = ClosestPoint(Line(B, C), A)", "f = Line(A, D)", "a = Line(B, C)"],
         "ArePerpendicular(f, a)", "AreEqual(D, B)"),
        (TRI + ["P = PointIn(Polygon(A, B, C))"], "AreCollinear(A, C, P)",
         "AreCollinear(A, B, P)"),
        (TRI + ["f(x) = x^2 - 1", "P = Root(f)"], "AreCollinear(A, P_{1}, P_{2})",
         "AreEqual(A, P_{1})"),
        (["A = (0, 0)", "B = (5, 1)", "C = (2, 4)", "c = Circle(A, B, C)", "D = Center(c)",
          "M = Midpoint(A, B)", "f = Line(D, M)", "g = Line(A, B)"],
         "ArePerpendicular(f, g)", "AreParallel(f, g)"),
        (["D = (0, 0)", "E = (5, 1)", "F = (2, 4)", "t = Polygon(D, E, F)", "G = Centroid(t)",
          "M = Midpoint(D, E)"], "AreCollinear(F, G, M)", "AreCollinear(D, E, G)"),
        (TRI + ["f = Line(A, B)", "g = Dilate(f, 2, C)"], "AreParallel(f, g)",
         "ArePerpendicular(f, g)"),
        (TRI + ["c = Circle(A, B)", "d = Dilate(c, 2, C)", "P = Point(d)"], "AreEqual(P, P)",
         "AreEqual(P, A)"),
        (TRI + ["l = {A, B}", "D = Element(l, 1)"], "AreEqual(D, A)", "AreEqual(D, B)")):
    proof("nopolynomials", script, true)
    proof("nopolynomials", script, false)

# A segment that cancels out, a difference that is zero, and one segment alone.
cases.topic("cancelled")
for statement in ("s + t - s == u", "s + t - s == 2u", "s - s == 0", "s + t == s", "0 / s == 0",
                  "(s / t) / (u / t) == 1", "(t - s) / (t - u) == 1", "s / (s - u) == 1",
                  "s / (s - u) == t / (s - u)", "(s - u) / (s - u) == 1", "t / (t - 2s) == 0",
                  "2t == 0", "t / 2 == 0", "s^2 == 0", "t == 0", "s / t == 0", "s t == 0",
                  "s^0 == 1", "s == t * 0", "s (t - 2s) / (t - 2s) == u"):
    proof("cancelled", HALF, statement)
proof("cancelled", HALF + ["a = 2s"], "a == a")
proof("cancelled", HALF + ["a = 2s", "c = 3s"], "a + s == 1c")

# Only a segment on the left of a number is a formula without an operation.
cases.topic("numberside")
for statement in ("2.5 == s", "3 == s", "0 == s", "-3 == s", "0 == 2s", "2.5 == 1s", "s == 2.5",
                  "s == -3", "2 == Distance(A, M)", "Distance(A, M) == 2"):
    proof("numberside", HALF, statement)
for extra, statement in ((["d = Distance(A, B)"], "5 == d"), (["d = Distance(A, B)"], "d == 5"),
                         (["a = 2s"], "3 == a"), (["a = 2s"], "a == 3")):
    proof("numberside", HALF + extra, statement)

# A quotient of the two eliminations that the reference cannot read back: a
# segment or a power beside several other factors, or a fraction.
cases.topic("unreadable")
for statement in ("s (s - t) (s - u) / 2 == 0", "s (s - t) (s - u) == 0",
                  "(s - t) (s - u) (s + 2u) == 0", "s u (s - t) == 0", "s u (s - t) (s - u) == 0"):
    proof("unreadable", THREE, statement)
for statement in ("0.5 s (t + u) == 1.5 s^2", "s (t + u) / 2 == 1.5 s^2",
                  "s (t + u) / t == 3 s^2 / t", "(s^2 u + s u^2) / 2 == s u t / 2",
                  "s (t + u) == 3 s^2", "u (s - t) (s + u) == 0", "s (s + u) == 0"):
    proof("unreadable", HALF, statement)
FOURTH = HALF + ["C = (2, 4)", "v = Segment(A, C)"]
for statement in ("v / (s + u) == v / t", "v (s + u) / t == v", "v == v (s + u) / t",
                  "v s + v u == v t", "v s + v u == 2 v t", "v s == v u"):
    proof("unreadable", FOURTH, statement)
SIDES3 = TRI + ["s = Segment(A, B)", "t = Segment(A, C)", "u = Segment(B, C)"]
for statement in ("u s / (u - t) == u t", "s u / (s - t) == s t", "s u / (s + t) == s t",
                  "s u == s t (s + t)", "s u / (s - t) == t", "1 / (2s) == 1", "3 / s == 2",
                  "2 == 1 / s", "1 / s - 2 == 0", "s^(-1) == 2", "1 / s == 1", "1 / s == 1 / 2",
                  "1 / s^2 == 2", "s + 1 / s == 2.5", "1 / s + t == 2", "2s == 1",
                  "s^2 / s == 0.5"):
    proof("unreadable", SIDES3, statement)

# A formula in one length: the reference divides by a coefficient when the
# segment is in a denominator.
cases.topic("onelength")
for statement in ("0.5s == 1", "0.5s == (0.5s)^2", "0.5s == s^2", "s == 0.5s^2", "s^2 / 2 == s",
                  "1 / s == s", "1 / s == 2s", "s / 2 == 3", "s^2 == 2", "2s^2 == 1", "2s^2 == s",
                  "(2s - 1) (s - 3) == 0", "(2s - 1) (s - 3) / 2 == 0", "s (2s - 1) == 0",
                  "1 / (s - 1) == 3", "1 / (2s - 1) == 3", "s / (s + 1) == 2 / 3", "1 / s^2 == 2s",
                  "4 / s^2 == 1", "2 / s == 3s", "s (s - 2) == 0", "s (s - 2) (s + 2) == 0",
                  "(s - 1) (s - 3) == 0", "s (s - 1) (s - 3) == 0", "(s - 1)^2 (s - 3) == 0",
                  "(s - 1)^2 (s - 3) (s - 4) == 0", "1 / s == 3 / s - 1", "0.3s == 1.2",
                  "0.5s == 0.25", "2s == 0.5", "s / 3 == 1.5", "1.5s == 2", "0.5s == 0.75", "s + 0.5 == 1",
                  "0.5s + 1 == 0", "s^2 == 0.5s", "s^2 - 0.5 == s", "0.5s^2 == 2", "0.5s^2 == s + 1.5",
                  "s^2 - s == 0.75", "0.5s == s - 1", "s / 2 + s / 3 == 1", "s^2 + 0.5s == 0.5"):
    proof("onelength", SIDES3[:4], statement)

# A power whose exponent is written as a quotient.
cases.topic("quotientpower")
for statement in ("s^(4/2) == t^2 / 4", "s^(4/2) == u^(4/2)", "s^(2/2) == u", "s^(-4/2) == u^(-2)",
                  "s^(-2/-1) == u^2", "(2s)^(4/2) == t^2", "s^(1/1) == u", "2^(4/2) s == 2t",
                  "s^(4*0.5) == u^2", "s^(4-2) == u^2", "s^(2*1) == u^2", "s^(4/2) == t^2",
                  "s^(0/2) == 1"):
    proof("quotientpower", HALF, statement)

# One segment, or a power of it, that is left alone.
cases.topic("onesegment")
for statement in ("-s == 0", "s - 2s == 0", "-s^2 == 0", "s^3 == 0", "-s^3 == 0", "0 == s^2",
                  "s == s + t", "s + t == s + 2t", "s - s == t^2", "s + t^2 == s", "u == u + s^2",
                  "s + t^3 == s", "s == s + t^3", "(u + t) - (u + s) == t",
                  "s + t + u == s + t", "s + t == s + t + u", "s + t + u^2 == s + t",
                  "s + t == s + t + u^2", "s + t + 2u == s + t", "s - s + t - t == u"):
    proof("onesegment", HALF, statement)
for statement in ("s + t^4 == s", "s == s + t^4", "s + 2t^3 == s", "s + t^5 == s", "s == s + t^5",
                  "s / t / u == 0", "s^3 / t / u == 0", "s t == 0", "s^2 t == 0", "s t^2 / u == 0",
                  "(s^2 - s t) / (s - t) == 0"):
    proof("onesegment", HALF, statement)
proof("onesegment", FOURTH, "s + t + u + v == s + t + u")
proof("onesegment", FOURTH, "s + t + u == s + t + u + v")
# A denominator with a minus sign gives the power its sign.
for statement in ("s + t^4 / (-2t) == s", "s - t^4 / (-2t) == s", "s - t^3 / 2 == s",
                  "s + t^3 / 2 == s", "s + t^3 (s - u) / (u - s) == s",
                  "s + t^3 (s - t) / (t - s) == s", "s - t^3 (s - t) / (t - s) == s",
                  "s - t^4 / (2t) == s", "s + t^4 / (2t) == s", "s - t^4 / t == s",
                  "s + t^4 / (-t) == s", "s - t^3 (s - t) / (s - t) == s",
                  "s - t^3 (t - s) / (t - s) == s", "s + t^3 / (-2) == s", "s - t^3 / (-2) == s",
                  "s + (-t^4) / (2t) == s", "s + (-2t^3) / 4 == s", "s == s + t^4 / (2t)"):
    proof("onesegment", HALF, statement)
# A quotient of two equal texts is 1 before the sign is lost.
for statement in ("s - t^3 u / u == s", "s - t^3 t / t == s", "s - (s - t) t^3 / (s - t) == s",
                  "s - t^3 ((s - t) / (s - t)) == s", "s - t^3 (2s - 2t) / (s - t) == s",
                  "s - t^3 (s - t)^2 / (s - t) == s", "s - t^3 (s - t)^2 / (s - t)^2 == s",
                  "s - t^3 (s - t) / (-t + s) == s", "s - t^3 (s - t) u / (s - t) == s",
                  "s - (s - t) / (s - t) t^3 == s", "s - t^3 (s - t) / (2 (s - t)) == s",
                  "s - t^3 / t == s", "s - t^3 (s + t) / (s + t) == s",
                  "s - t^3 (s - t) (s + t) / ((s - t) (s + t)) == s", "s - t^3 / (s - t) (s - t) == s",
                  "s - t^2 (t (s - t)) / (s - t) == s", "s - t^3 (2t) / (2t) == s",
                  "s - t^3 u^2 / u^2 == s", "s - t^3 * (s - t) / (s - t) == s",
                  "s - t^3 * u / u == s", "s - (s - t) / (s - t) * t^3 == s"):
    proof("onesegment", HALF, statement)

# Parallel and perpendicular with a line that is another command.
cases.topic("inlineline")
for script, statement in (
        (["g = Line(B, C)"], "PerpendicularLine(A, g) ⟂ g"),
        (["f = Line(A, B)"], "Line(C, f) ∥ f"),
        (["f = Line(A, B)"], "f ∥ Line(C, f)"),
        (["f = Line(A, B)"], "Line(C, f) ⟂ f"),
        (["f = Line(A, B)"], "PerpendicularLine(C, f) ⟂ f"),
        (["f = Line(A, B)"], "PerpendicularLine(C, f) ∥ f"),
        (["f = Line(A, B)", "s = Segment(A, B)"], "PerpendicularBisector(s) ⟂ f"),
        (["f = Line(A, B)"], "PerpendicularBisector(A, B) ⟂ f"),
        (["f = Line(A, B)"], "PerpendicularLine(A, f) ∥ PerpendicularLine(B, f)")):
    proof("inlineline", TRI + script, statement)
cases.case("inlineline", TRI + ["f = Line(A, B)", "p = Prove(Line(C, f) ∥ f)",
                                "q = ProveDetails(Line(C, f) ∥ f)"], [])

# The side of a regular polygon is the segment of a distance.
cases.topic("regularside")
REGULAR = HALF[:3] + ["s = Segment(A, M)", "poly = Polygon(A, B, 4)"]
for extra, statement in (([], "Distance(A, B) == 2 s"), ([], "Distance(B, A) == 3 s"),
                         ([], "2 s == Distance(A, B)"), (["t = Segment(A, B)"], "Distance(A, B) == 2 s"),
                         (["d = Distance(A, B)"], "d == 2 s")):
    proof("regularside", REGULAR + extra, statement)

# The conditions of a formula in three lengths.
cases.topic("threelengths")
for statement in ("s + u == t", "0.5 (t + u) == 1.5 s", "s / (t + u) == 1 / 3", "s / u + t / u == 3",
                  "s + u == 2t"):
    proof("threelengths", HALF, statement)

# The names of the lines of a condition stay when a line is made later and
# the construction is built again.
cases.topic("latername")
LATER = FOUR + ["h = Line(E, Line(A, C))", "k = Line(E, Line(B, D))", "X = Intersect(h, k)"]
for line in ("m = Line(A, C)", "f_{1} = 3"):
    proof("latername", LATER, "AreEqual(X, E)",
          [{"action": "append", "line": line}, {"action": "redefine", "line": "E = (4, -3)"}])

# The CAS refuses the name of a segment with an index in braces.
cases.topic("indexname")
for name in ("s_{1}", "s_1", "s_{12}", "s'", "s1", "\u03b1", "sin1", "\u015b"):
    INDEXED = [*HALF[:3], f"{name} = Segment(A, M)", HALF[4]]
    for statement in (f"{name} == t / 2", f"2{name} == t", f"{name} == 3t"):
        proof("indexname", INDEXED, statement, details=name.isascii())
INDEXED = [*HALF, "s_{1} = Segment(M, A)"]
for statement in ("s_{1} == s", "s_{1} == 2", "2s_{1} == 3", "s_{1} + t - s_{1} == 2u", "s_{1} == Distance(A, M)",
                  "2s == Distance(A, B)", "2s_{1} == Distance(A, B)", "2 == s_{1}", "s_{1} t == 0"):
    proof("indexname", INDEXED, statement)
proof("indexname", [*HALF, "a_{1} = 2s"], "t == a_{1}")
proof("indexname", [*HALF, "a_{1} = 2s"], "2t == 2a_{1}")
proof("indexname", [*HALF, "a_{1} = 2s"], "2t == 3a_{1}")

# A quotient in more than three lengths, and a power beside the other factors.
cases.topic("fourlengths")
FOUR_LENGTHS = [*HALF, "C = (2, 4)", "v = Segment(A, C)", "w = Segment(B, C)", "m = Segment(M, C)"]
for statement in ("(s + u) v w == t v w", "v^2 + w^2 == 2m^2 + t^2 / 2", "v^2 + w^2 == 2m^2 + t^2 / 3",
                  "s v / u == w", "(v^2 + w^2) / 2 == m^2 + s^2"):
    proof("fourlengths", FOUR_LENGTHS, statement)
for statement in ("(s - u)^2 (v - w) == 0", "v^2 + w^2 == 2m^2 + 2s u", "(s + u) (v^2 + w^2) == t (2m^2 + 2s^2)",
                  "s^3 + v^3 == u^3 + v^3"):
    proof("fourlengths", FOUR_LENGTHS, statement, details=False)
proof("fourlengths", HALF, "1 / s + 1 / t + 1 / u == 5 / t", details=False)

cases.write()
