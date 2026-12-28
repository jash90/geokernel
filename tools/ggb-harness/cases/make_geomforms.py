#!/usr/bin/env python3
"""GeoGebra command overloads for lines, measures, paths and polygons."""

from caselib import Cases, mv, num, pt, setn

cases = Cases("geomforms")
case = cases.case

for start, end, through in [
    ((-2, 3), (4, 1), (3, 7)),
    ((1, 1), (1, 5), (0, 0)),
    ((3, 2), (-4, 2), (-3, 2)),
]:
    case("ray", [pt("A", *start), pt("B", *end), pt("P", *through),
                 "r = Ray(A, B)", "l = Line(P, r)", "m = OrthogonalLine(P, r)",
                 "t = Slope(r)", "d = Distance(P, r)", "u = Distance(r, P)",
                 "v = Distance(l, r)", "W = ClosestPoint(r, m)"],
         [mv("P", *start), mv("B", *start), mv("B", 0, 6), mv("P", -4, 2)])

case("normal", [pt("A", 0, 0), pt("P", 5, 2), num("r", 3),
                "k = Circle(A, r)", "l = OrthogonalLine(P, k)"],
     [mv("A", -2, 1), setn("r", 0), setn("r", 2), mv("P", 0, 1), mv("P", 1, 2)])
case("normal", [pt("A", -3, 0), pt("B", 3, 0), pt("P", 4, 3), num("r", 5),
                "k = Ellipse(A, B, r)", "l = OrthogonalLine(P, k)"],
     [setn("r", 4), mv("P", 0, 0), mv("P", -2, 4), mv("B", -3, 0)])

for length in (0, 2, 4.5):
    case("segment", [pt("A", 2, -1), num("n", length), "s = Segment(A, n)"],
         [mv("A", 0, 3), setn("n", 5), setn("n", 0), setn("n", -2), setn("n", 2)])
case("segment", [pt("A", 2, 2), "s = Segment(A, 2.5)"], [mv("A", -3, 1)])
case("segment", [pt("A", 0, 0), pt("B", 3, 0), pt("C", 0, 2),
                 "p = Polygon(A, B, C)", "s = Segment(A, B, p)"],
     [mv("B", 0, 0), mv("B", 2, 0)])

for f in ("a * x + 3", "x^2 + a * x", "a * sin(x)", "sqrt(1 + x)"):
    case("slope", [num("a", 3), f"f(x) = {f}", "m = Slope(f)"],
         [setn("a", -4), setn("a", 0), setn("a", 2.5)])

case("area", [pt("A", -3, 0), pt("B", 3, 0), num("r", 5),
              "k = Ellipse(A, B, r)", "s = Area(k)", "q = Radius(k)"],
     [setn("r", 3), setn("r", 2), setn("r", 4), mv("B", -3, 0)])
case("area", [pt("A", 0, 0), pt("B", 3, 0), pt("C", 0, 2),
              "k = CircularArc(A, B, C)", "s = CircularSector(A, B, C)",
              "r = Radius(k)", "q = Radius(s)"],
     [mv("B", 0, 0), mv("B", 6, 0), mv("C", 0, -2)])
case("area", [pt("A", -3, 0), pt("B", 3, 0), num("r", 2),
              "k = Hyperbola(A, B, r)", "s = Area(k)", "q = Radius(k)"],
     [setn("r", 4), mv("B", -3, 0)])

for index in (1, 2, 3, 4, 5, 6, 9, 13, 99, 100, 354, 999, 1500, 2201, 2925, 3053):
    case("trianglecenter", [pt("A", -2, 1), pt("B", 6, -1), pt("C", 1, 5),
                            num("n", index), "X = TriangleCenter(A, B, C, n)"],
         [mv("C", 2, 0), mv("C", -2, 1), mv("C", 1, 5),
          setn("n", 1.9), setn("n", 2), setn("n", 3054), setn("n", index)])
case("trianglecenter", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 3),
                        "X = TriangleCenter(A, B, C, 2)"], [mv("A", 4, 0), mv("C", 4, 0)])

for path, script, steps in [
    ("k", [pt("A", 0, 0), num("r", 3), "k = Circle(A, r)"],
     [setn("r", 1), setn("r", 0), mv("A", 2, 1), setn("r", 3)]),
    ("k", [pt("A", -3, 0), pt("B", 3, 0), num("r", 5), "k = Ellipse(A, B, r)"],
     [setn("r", 4), mv("B", 0, 3), mv("P", 0, 0)]),
    ("k", [pt("A", -3, 0), pt("B", 3, 0), num("r", 2), "k = Hyperbola(A, B, r)"],
     [setn("r", 1), mv("P", -4, -3), mv("P", 0, 0)]),
    ("k", [pt("A", 0, 1), pt("B", 0, -1), pt("C", 3, -1),
           "l = Line(B, C)", "k = Parabola(A, l)"],
     [mv("P", -3, 4), mv("P", 0, 5), mv("A", 0, 0)]),
    ("k", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 4), "k = CircularArc(A, B, C)"],
     [mv("P", -4, 2), mv("C", 0, -4), mv("B", 0, 0)]),
    ("k", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 4), "k = CircularSector(A, B, C)"],
     [mv("P", -4, 2), mv("C", 0, -4)]),
    ("k", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 4), "k = Polygon(A, B, C)"],
     [mv("P", 1, 1), mv("B", 0, 0), mv("B", 4, 4)]),
    ("k", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 4), "k = PolyLine(A, B, C)"],
     [mv("P", 1, 1), mv("B", 0, 0), mv("B", 4, 4)]),
    ("k", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 4), "k = {A, B, C}"],
     [mv("P", 1, 1), mv("A", 4, 0), mv("C", 1, 1)]),
    ("f", [num("a", 2), "f(x) = a * x + 1"],
     [setn("a", 0), setn("a", -3), mv("P", 1, 1)]),
    ("f", [num("a", 1), "f(x) = a * x^2"],
     [setn("a", 0.25), mv("P", -2, 4), setn("a", 0)]),
]:
    case("closest", script + [pt("P", 6, 2), f"X = ClosestPoint({path}, P)",
                               f"Y = ClosestPoint(P, {path})", f"d = Distance(P, {path})",
                               f"q = Distance({path}, P)"], steps)

case("tangent", [pt("A", -3, 0), pt("B", 3, 0), pt("P", -4, 4), pt("Q", 4, 4), num("r", 5),
                 "k = Ellipse(A, B, r)", "l = Line(P, Q)", "s = Ray(P, Q)",
                 "u = IsTangent(l, k)", "v = IsTangent(s, k)"],
     [setn("r", 4), mv("Q", -4, 4), mv("P", -4, 0), setn("r", 3), setn("r", 5)])
case("tangent", [pt("A", 0, 0), pt("B", 0, 2), pt("P", -4, 2), pt("Q", -2, 2),
                 "k = Circle(A, B)", "l = Ray(P, Q)", "u = IsTangent(l, k)"],
     [mv("Q", -5, 2), mv("B", 0, 3), mv("B", 0, 0)])

case("pointin", [pt("A", 1, 1), num("r", 3), "k = Circle(A, r)", "P = PointIn(k)"],
     [mv("A", 6, 3), setn("r", 2), setn("r", 0), setn("r", 5)])
case("pointin", [pt("A", 5, 2), num("r", 3), "k = Circle(A, r)", "P = PointIn(k)"],
     [mv("A", 6, 3), setn("r", 2), setn("r", 0), setn("r", 5)])
case("pointin", [pt("A", -3, -2), pt("B", 5, -2), pt("C", 0, 5),
                 "k = Polygon(A, B, C)", "P = PointIn(k)"],
     [mv("A", -5, -4), mv("C", 0, -2), mv("C", 0, 6)])
case("pointin", [pt("A", 2, 1), pt("B", 5, 1), pt("C", 2, 4),
                 "k = Polygon(A, B, C)", "P = PointIn(k)"],
     [mv("A", 2, 2), mv("C", 2, 2), mv("C", -2, 4)])
case("pointin", [pt("A", -3, 0), pt("B", 3, 0), num("r", 5),
                 "k = Ellipse(A, B, r)", "P = PointIn(k)"],
     [mv("B", 0, 3), setn("r", 4), mv("A", -4, 0)])
case("pointin", [pt("A", 1, 1), pt("B", 4, 1), pt("C", 1, 4),
                 "k = CircularSector(A, B, C)", "P = PointIn(k)"],
     [mv("A", -1, -1), mv("B", 2, -1), mv("C", -1, 2)])

case("rigidpolygon", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 1, 2),
                      "p = RigidPolygon(A, B, C)"], [mv("A", 3, 2)])
case("rigidpolygon", [pt("A", 1, 1), pt("B", 5, 1), pt("C", 2, 3),
                      "p = Polygon(A, B, C)", "q = RigidPolygon(p)"],
     [mv("B", 4, 4), mv("C", 5, 1)])
case("rigidpolygon", [pt("A", 1, 1), pt("B", 5, 1), pt("C", 2, 3), num("u", 2), num("v", -3),
                      "p = Polygon(A, B, C)", "q = RigidPolygon(p, u, v)"],
     [mv("B", 4, 4), setn("u", 4), setn("v", 2), mv("C", 5, 1)])
case("rigidpolygon", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 1, 2),
                      "p = RigidPolygon(A, B, C)"],
     [mv("A", 3, 2), mv("B", 3, 6), mv("B", 3, -2), mv("A", 0, 0)])

# Direct manipulation.
case("segment", [pt("A", 0, 0), num("n", 2), "s = Segment(A, n)"],
     [mv("B", 0, 4), setn("n", 3), mv("A", -2, 0)])
case("pointin", [pt("A", 0, 0), num("r", 2), "k = Circle(A, r)", "P = PointIn(k)"],
     [mv("P", 0, 3), mv("A", 2, 0), setn("r", 3)])
case("pointin", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 4),
                 "k = CircularArc(A, B, C)", "P = PointIn(k)"],
     [mv("C", -4, 0), mv("B", 3, 0), mv("A", 1, 1)])
case("closest", ["f(x) = sin(x)", pt("P", 2, 3),
                 "X = ClosestPoint(f, P)", "d = Distance(P, f)"],
     [mv("P", -2, -2), mv("P", 0, 0)])

# AlgoDistancePointObject projects onto a polynomial by finding the
# stationary points of squared distance. Include ties and loss of degree.
for body in ["x^2 + a", "a x^2", "a x + 1", "3", "x^2 - a x + 1", "(x + 1)^2 - a",
             "x^3 - a x", "x^4 - a x^2", "a (x - 1)^2", "(x^2 + a) / 2"]:
    for x, y in [(1, 3), (0, 5), (0, 0), (-3, -2)]:
        case("polynomialprojection", [num("a", 2), "f(x) = " + body, pt("P", x, y),
                                      "X = ClosestPoint(f, P)", "d = Distance(P, f)"],
             [setn("a", 1), mv("P", 0, 4), mv("P", 2, 7), setn("a", 0),
              {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])

# AlgoClosestPoint reuses the curve parameter at the previous projection.
# This affects the numerical search even on a circle parametrised by t.
for body in ["cos(t),sin(t),t,0,2 π", "a cos(t),sin(t),t,0,2 π",
             "t,t^2+a,t,-3,5", "t+a,t^2,t,0,3", "2t,1+t,t,-2,4"]:
    for x, y in [(1, 3), (0, 5), (0, 0), (-3, -2)]:
        case("curveprojection", [num("a", 2), pt("A", x, y), "w = Curve(" + body + ")",
                                 "X = ClosestPoint(w, A)"],
             [setn("a", 1), mv("A", 2, 7), mv("A", -1, 3),
              {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])

# Compare Function as a named object and as a nested argument, including
# what the XML reader reconstructs from the interval.
for source in ["f", "x^2+a"]:
    for label in ["u", "Function(" + source + ", 1, 3)"]:
        for line in ["Point({})", "Point({}, 0.25)", "ClosestPoint({}, A)", "Intersect({}, g)"]:
            case("restrictedgraph", [num("a", 2), pt("A", 1, 3), "f(x) = x^2+a", "g(x) = 2x+2",
                                      "u = Function(" + source + ", 1, 3)", "X = " + line.format(label)],
                 [setn("a", 1), mv("A", 2, 7), {"action": "reload_ggb"},
                  setn("a", 2), mv("A", 1, 3), {"action": "reload_ggb"}])

# Point on conditional graphs: operand order, strictness, && and else.
single = ["x < a", "a > x", "x <= a", "a >= x",
          "x > a", "a < x", "x >= a", "a <= x"]
double = ["a < x < 3", "a <= x <= 3", "3 > x > a", "3 >= x >= a",
          "a < x && x < 3", "x < 3 && a < x", "a <= x && x <= 3"]
plain = ["If(" + c + ", x^2+1)" for c in single + double + ["2x < a"]]
other = ["If(" + c + ", x^2+1, 5-x)"
         for c in ["x < a", "x >= a", "a <= x <= 3", "a < x && x < 3"]]
for body in plain + other:
    case("conditionalpath",
         [num("a", 1), "f(x) = " + body, "X = Point(f)"],
         [mv("X", 2, 5), mv("X", 1, 2), mv("X", -2, 5),
          {"action": "undo"}, {"action": "redo"},
          mv("X", 3, 10), mv("X", 5, 4),
          setn("a", 2), mv("X", 2, 5), {"action": "undo"},
          {"action": "reload_ggb"}, mv("X", -2, 5),
          setn("a", 4), mv("X", 2, 5), setn("a", 1),
          {"action": "reload_ggb"}])

# Intersection in either operand order, with several or no admissible roots.
for restriction in ["a <= x <= 3", "x < a", "x > a", "x^2 <= a", "x <= a && x >= -2"]:
    for source in ["f, g", "g, f", "f, l", "l, f"]:
        case("conditionalintersection",
             [num("a", 1), "f(x) = If(" + restriction + ", x^2)", "g(x) = 4 + 0x",
              "l: y = 4", "X = Intersect(" + source + ")"],
             [setn("a", 2), setn("a", -3), setn("a", 4), {"action": "undo"},
              {"action": "redo"}, {"action": "reload_ggb"}, setn("a", 1)])

# A move immediately after reading a path may see a different expression
# tree than a move at construction time. Exercise both orders.
for predicate in ["x < a", "x >= a", "a <= x <= 3", "a <= x && x <= 3"]:
    for history in [[], [{"action": "reload_ggb"}], [{"action": "undo"}, {"action": "redo"}]]:
        case("conditionalmove", [num("a", 1), "f(x) = If(" + predicate + ", x^2+1)",
                                 "X = Point(f)"],
             [mv("X", 1.5, 3)] + history
             + [mv("X", -2, 5), mv("X", -2, 5), mv("X", 3, 10), mv("X", 3, 10),
                mv("X", 4, 17), setn("a", 2), mv("X", -2, 5), mv("X", 5, 4)])

# Observe the retained projection through a dependent number and through
# reading the document at a position where a fresh search changes the root.
for path in ["cos(t),sin(t),t,0,2 π", "a cos(t),sin(t),t,0,2 π",
             "t,t^2,t,-3,3", "cos(2t),sin(t),t,0,2 π"]:
    for reader in ["p = PathParameter(X)", "p = x(X)"]:
        case("projectionreload",
             [num("a", 2), pt("A", 1, 3), "w = Curve(" + path + ")",
              "X = ClosestPoint(w, A)", reader, "Y = (2p, 5)"],
             [setn("a", 1), mv("A", 2, 7), {"action": "reload_ggb"},
              mv("A", 1, 3), mv("A", 2, 7), {"action": "undo"}, {"action": "redo"},
              mv("A", 0, 0), {"action": "reload_ggb"}])

# Simplification during pointChanged applies to the shared function, not
# to one of the points on it. A helper condition is expanded on update.
for source in ["If(x>=1,x^2)", "If(x>=1,x^2+a)", "If(x>=a,x^2)",
               "If(x>=a,g(x))", "If(1<=x<=3,x^2+a)", "If(a<=x<=3,x^2)",
               "If(a<=x<=3,g(x))", "Function(g,1,3)", "Function(x^2+a,1,3)",
               "Function(x^2,a,3)"]:
    for peer in ["X", "Y"]:
        case("sharedgraph",
             [num("a", 1), "g(x) = x^2+a", "f(x) = " + source,
              "X = Point(f)", "Y = Point(f)"],
             [setn("a", 2), mv(peer, -2, 5), mv("X", -2, 5), {"action": "reload_ggb"},
              mv(peer, -2, 5), mv("X", -2, 5), setn("a", 1), mv(peer, 3, 10),
              mv("X", -2, 5), {"action": "reload_ggb"}, mv("X", -2, 5)])

# A no-op move can still simplify a shared comparison for the next point.
for source in ["If(x>=a,x^2+1)", "If(a<x,x^2+1)", "If(a<=x<=3,x^2+1)",
               "If(a<=x && x<=3,x^2+1)", "Function(x^2+1,a,3)"]:
    for peer in ["X", "Y"]:
        for outside in [-2, 4]:
            case("sharednoop",
                 [num("a", 1), "f(x) = " + source, "X = Point(f)", "Y = Point(f)"],
                 [mv("X", 2, 5), mv("Y", 2, 5), {"action": "reload_ggb"},
                  mv(peer, 2, 5), mv("X", outside, 9), {"action": "undo"},
                  {"action": "redo"}, {"action": "reload_ggb"}, mv(peer, 2, 5),
                  mv("Y", outside, 9), setn("a", 2), mv("Y", -2, 5),
                  {"action": "reload_ggb"}])

# Reading ClosestPoint sets its coordinates and then recomputes it.
# Repeat at the centre, where every point on the circle is a minimum.
for source in ["cos(t),sin(t)", "sin(t),cos(t)", "t,t^2", "t,2t+1", "t^2,t"]:
    for start in ["(1,3)", "(2,7)"]:
        for reader in ["B = X + (1,0)", "B = 2 X"]:
            case("curvereaders",
                 ["A = " + start, "w = Curve(" + source + ",t,0,2 π)",
                  "X = ClosestPoint(w,A)", "p = PathParameter(X)", reader,
                  "Y = ClosestPoint(w,B)", "q = PathParameter(Y)"],
                 [mv("A", 2, 7), {"action": "reload_ggb"}, mv("A", 0, 0),
                  {"action": "reload_ggb"}, {"action": "reload_ggb"},
                  mv("A", 1, 3), {"action": "undo"}, {"action": "redo"},
                  {"action": "reload_ggb"}])

# Desktop may serialize the algorithm for the interval search instead of
# the single-argument Root command entered at the input bar.
for function in ["sin(x)", "cos(x)", "cos(x) + a", "x^2 + sin(x)",
                 "sqrt(x)", "x^2-a", "exp(x)-a", "1/x", "x^3-x", "x^2+a"]:
    for reader in ["R = Root(f)", "R = Extremum(f)"]:
        case("rootreopen", [num("a", 1), "f(x) = " + function, reader],
             [{"action": "reload_ggb"}, setn("a", 2), {"action": "reload_ggb"},
              setn("a", 0), {"action": "undo"}, {"action": "redo"},
              {"action": "reload_ggb"}])

# Coordinates within MIN_PRECISION can keep an earlier parameter. A
# freshly loaded construction starts with a different seed.
for path in ["Curve(t, 0, t, 0, 1)", "Curve(t, t^2, t, 0, 1)",
             "Curve(t, t, t, -1, 1)", "Curve(t, 0, t, -1, 1)"]:
    for x, y in [(0, 0), (0.25, 0), (1, 0), (0, 3), (0.5, 0.5)]:
        end = -1 if x == 1 else 1
        reload = dict(action="reload_ggb")
        case("retainedcurve", [pt("A", x, y), "w = " + path,
              "X = ClosestPoint(w, A)", "p = PathParameter(X)", "B = X + (1, 0)"],
             [mv("A", x + end * 0.000008, y), reload, reload,
              mv("A", x - end * 0.000004, y), dict(action="undo"), dict(action="redo"),
              reload, mv("A", x + end * 0.000012, y), reload])

cases.write()
