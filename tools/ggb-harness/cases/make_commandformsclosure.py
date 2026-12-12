"""Small deterministic inputs for command forms with platform-sensitive cases."""

from caselib import Cases, mv, setn

cases = Cases("commandformsclosure")

cases.case("mod", ["a = 17", "r = Mod(a, 5)"], [setn("a", -17)])
cases.case("degree", ["a = 2", "f(x) = a x^4 + x^2", "n = Degree(f)"], [setn("a", 0)])
cases.case("spline", ["A = (0, 0)", "B = (1, 2)", "C = (2, 0)", "L = {A, B, C}",
                      "s = Spline(L)", "d = Derivative(s)", "t = Spline(L, 3)"],
           [mv("B", 1, 3)])
cases.cases[-1]["sample_curves"] = True
cases.case("locus", ["a = Slider(0, 3)", "P = (a, a^2)", "g = Locus(P, a)"],
           [setn("a", 2)])
cases.case("pen", ["s = PenStroke((0, 0), (1, 0))"], [])
cases.case("prove", ["b = true", "a = Prove(b)", "d = ProveDetails(b)"], [])
cases.case("sequence", ["a = 3", "k = 7", "L = Sequence((k, k^2), k, 1, a)"], [setn("a", 5)])
cases.case("sum", ["a = 3", "L = {a, 4, 5}", "s = Sum(L)"], [setn("a", -2)])
cases.case("delaunay", ["A = (0, 0)", "B = (3, 0)", "C = (0, 2)", "L = {A, B, C}",
                        "g = DelaunayTriangulation(L)"], [])
cases.case("tree", ["A = (0, 0)", "B = (3, 0)", "L = {A, B}", "g = MinimumSpanningTree(L)",
                     "h = MinimumSpanningTree(A, B)"], [])
cases.case("distance", ["A = (0, 0)", "B = (3, 0)", "s = Segment(A, B)", "L = {s}", "b = true",
                         "g = ShortestDistance(L, A, B, b)"], [])
cases.case("implicit", ["c: x^3 + y^2 = 1", "d: x^3 - y^2 = -1", "P = Intersect(c, d)"], [])

cases.write()
