"""Saved expression operations also accepted by the algebra input."""

from caselib import Cases, mv, setn

cases = Cases("importexpressions")

cases.case("matrix", [
    "n = 2",
    "m = {{1, 3}, {0, 1}}",
    "p = {{2, 1}} * m^n",
    "q = m^(-1)",
    "r = m^0",
    "s = m * {{1}, {2}, {3}}",
], [setn("n", 3)])

cases.case("constantintersection", [
    "f(x) = x^2",
    "h = 9",
    "A = Intersect(f, h, 1)",
    "B = Intersect(f, h, 2)",
    "L = {Intersect(f, 4)}",
], [setn("h", 16)])

# A polygon, a polyline, an arc, a sector and a segment are numbers: the
# area or the length.
shapes = "shapenumbers"
polygon = ["A = (0, 0)", "B = (3, 0)", "C = (0, 3)", "p = Polygon(A, B, C)"]
undone = [mv("B", 5, 0), {"action": "undo"}, {"action": "redo"}]
saved = [mv("B", 5, 0), {"action": "reload_ggb"}, mv("B", 1, 0), mv("B", 0, 0)]
operators = ["n = p / 2", "m = n + 1", "k = 2p", "q = p + 1", "r = sqrt(p)", "u = -p", "v = p^2", "w = abs(p)",
             "d = p - p", "e = p * 1°", "g = sin(p)", "h = 1 / p"]
cases.case(shapes, polygon + operators, saved)
cases.case(shapes, polygon + operators, undone)
cases.case(shapes, polygon + ["n = If(p > 4, 1, 2)", "o = p > 4", "j = p == 4.5", "d = p != 4.5", "e = p > 4 && p < 9",
                              "l = {p / 2, p + 1}", "s = Sum(l)", "t = p <= 4.5"], saved)
cases.case(shapes, polygon + ["D = (p, 1)", "E = (p; 30°)", "F = (1; p)", "G = A + (p, 0)", "H = p (1, 2)",
                              "u = p (1, 1) - (0, p)"], saved)
cases.case(shapes, polygon + ["f(x) = p x", "n = f(2)", "g(x) = x^2", "m = g(p)", "k = f(p)", "h(x) = p + x^2",
                              "q = h(1)", "r = Integral(h, 0, 1)", "P = Intersect(f, h, 1)", "t = g(p / 2)",
                              "v = Tangent(1, f)", "w(x) = f'(x)", "j = w(2)", "i(x) = If(x > p, x, p)", "o(x) = p", "l = o(1)"], saved)
cases.case(shapes, ["A = (0, 0)", "B = (3, 0)", "s = Segment(A, B)", "n = (s, 1)", "m = (s; 30°)", "k = A + (s, 0)",
                    "f(x) = x^2", "q = f(s)", "r = s / 2", "u = (1, s)", "v = -s", "h(x) = s x", "w = h(s)"], saved)
cases.case(shapes, ["A = (0, 0)", "B = (3, 0)", "C = (0, 3)", "a = CircularArc(A, B, C)", "s = CircularSector(A, B, C)",
                    "w = PolyLine(A, B, C)", "n = a / 2", "m = s / 2", "k = w / 2", "D = (a, s)", "E = (w; 1)",
                    "f(x) = a x", "g(x) = x + s", "h(x) = x w", "q = f(w)", "r = sqrt(s) + a^2 - w", "b = a < w", "u = If(s > 7, a / 1, w / 1)"], saved)
cases.case(shapes, polygon + ["i: x + p y = 1", "g: y = p x + 1", "h: p x + y = 2", "o: x^2 + y^2 = p"], saved)
cases.case(shapes, polygon + ['s = "area " + (p + 1)', 't = "" + p', 'u = "a" + p / 2'], saved)
cases.case(shapes, polygon + ["n = Mod(p, 2)", "m = Max(p, 1)", "k = floor(p)", "r = round(p, 1)", "q = p!",
                              "u = random() 0 + p", "v = atan2(p, 1)"], saved)
cases.case(shapes, ["A = (0, 0)", "B = (1, 0)", "C = (1, 1)", "D = (0, 1)", "p = Polygon(A, B, C, D)", "n = p / 0",
                    "m = 1 / (p - 1)"], [mv("B", 5, 0), mv("C", 0, 1)])

# An arc in a function: only a function of one variable that reads the arc itself is undefined.
read = "arcfunctions"
arcs = ["r = CircularArc((0, 0), (1, 0), (0, 1))", "v = CircularSector((0, 0), (1, 0), (0, 1))", "D = (1, 0)"]
reload = [{"action": "reload_ggb"}]
cases.case(read, arcs + ["g(x, y) = x + y (r != v)", "n = g(1, 2)", "h(x, y) = r x + y", "m = h(1, 2)",
                         "i(x, y) = x + y > 1 && r != v", "q(x, y) = If(D ∈ r, x, 2) + y", "s = q(3, 1)"], reload)
cases.case(read, arcs + ["c = Curve(t (r != v), t, t, 0, 1)", "P = c(0.5)"], reload)
cases.case(read, arcs + ["c = Curve(r cos(t), t, t, 0, 1)", "P = c(0)"], reload)
cases.case(read, arcs + ["f(x) = x IsDefined(r)", "n = f(2)", "h(x) = x > 1 && IsDefined(r)", "i(x) = If(IsDefined(r), x, 2)", "k = i(3)",
                         "o(x) = If(D ∈ r, x, 2)", "p = o(3)", "s(x) = x Radius(r)", "t = s(2)"], reload)
cases.case(read, arcs + ["f(x) = x (D ∈ r)", "n = f(2)", "g(x) = r + x", "m = g(3)"], reload)

cases.write()
