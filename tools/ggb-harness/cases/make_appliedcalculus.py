#!/usr/bin/env python3
"""Writes cases/appliedcalculus.json: functions that calculus commands made,
used wherever a function can be used.

The sources are chosen so that GeoGebra answers without the CAS (the harness
runs without one): polynomial derivatives and antiderivatives, `NDerivative`
and `NIntegral` rule trees, `Polynomial` of points, the freehand function of
a list and the empty data function. `SolveODE` needs the CAS for its
symbolic solution and is left to kernel tests. The coefficients of a
polynomial derivative or antiderivative are printed as the fractions
GeoGebra's symbolic polynomial resolves them to, and a power above the
expansion degree keeps the rule tree of the derivative. The
consumers apply the function in numbers, points, function bodies, lists,
sequences, curves and vectors, search its roots and extrema, integrate and
measure it, differentiate it again, copy it out of a list, transform it, and
print it. The topic `nocas` pins what stays undefined without the CAS.

The inputs only describe what to run. Snapshots come exclusively from
running GeoGebra through the harness
(`harness.sh golden appliedcalculus`).
"""

from caselib import Cases, mv, num, pt, setn

cases = Cases("appliedcalculus")
case = cases.case
topic = cases.topic

SOURCES = (
    ("derivative", ["f(x) = x^3 - 3x", "g = Derivative(f)"]),
    ("numeric", ["f(x) = x^2 sin(x)", "g = NDerivative(f)"]),
    ("integral", ["f(x) = 6x^2 - 6", "g = Integral(f)"]),
    ("points", ["g = Polynomial({(0, 1), (1, 3), (2, 7)})"]),
)
# The consumers whose numeric search agrees for every source, and those
# that need a polynomial: `Min`, `Max` and `Extremum` near a flat extremum
# and the upper and lower sums at the boundary of a rectangle search with
# GeoGebra's own tolerance, which the kernel meets for a quadratic only.
EVERY = [
    "R = Root(g, -2, 0)", "l = Roots(g)", "t = Tangent(1, g)", "A = (1, 2)", "u = Tangent(A, g)",
    "Q = Intersect(g, xAxis)", "B = (1, 1)", "C = ClosestPoint(g, B)", "d = Distance(B, g)",
    "w = TurningPoint(g)", "n = Degree(g)", "o = Coefficients(g)",
]
QUADRATIC = ["ext = Extremum(g)", "N = Min(g, -2, 0)", "X = Max(g, 0, 2)"]
POLYNOMIAL = ["ext = Extremum(g)"]

# ------------------------------------------------------ applying the function
topic("apply")
for name, source in SOURCES:
    case("apply", source + [
        "q = g(3)", "r = g(1 + 2)", "P = (2, g(2))", "h(x) = g(x) + 1", "k(x) = g(x + 1)",
        "l = {g(1), g(2), g(3)}", "m = Sequence(g(j), j, 1, 5)", "s = Sum(g(j), j, 1, 5)",
        "c = Curve(t, g(t), t, 0, 4)", "O = (0, 0)", "cir = Circle(O, g(1))",
    ], [])
case("apply", ["f(x) = x^3 - 3x", "g = Derivative(f)", "h(x) = g(x) g(x)", "k(x) = g(g(x))",
               "n = Product(g(j), j, 1, 3)", "p = Zip(g(j), j, {1, 2, 3})",
               "u = Sort({g(3), g(1), g(2)})", "v = Max({g(1), g(2)})"], [])
case("apply", ["f(x) = sin(x)", "a = 0", "b = 1", "c = 4", "g = NIntegral(f, a, b, c)",
               "q = g(1)", "h(x) = g(x) + 1", "P = (2, g(2))"], [setn("c", 2), setn("c", 4)])
case("apply", ["g = Function({0, 4, 1, 2, 3, 4, 5})", "q = g(2)", "h(x) = g(x) + 1",
               "k(x) = g(x + 1)", "P = (3, g(3))", "l = Sequence(g(j), j, 1, 5)", "c = Curve(t, g(t), t, 0, 4)"],
     [])
case("apply", ["g = Function()", "q = g(3)", "h(x) = g(x) + 1", "P = (1, g(1))", "b = IsDefined(g)",
               "l = {g, g}", "r = Integral(g, 0, 1)"], [])
# ------------------------------------------------------ a slider in the source
topic("slider")
case("slider", ["a = 2", "f(x) = a x^3", "g = Derivative(f)", "q = g(3)", "h(x) = g(x) + 1",
                "R = Root(g, -5, 5)", "int = Integral(g, 0, 3)", "P = (1, g(1))"],
     [setn("a", 3), setn("a", -1), setn("a", 0), setn("a", 0.5)])
case("slider", ["a = 2", "f(x) = a sin(x)", "g = NDerivative(f)", "q = g(3)", "h(x) = g(x) + 1",
                "k = Length(g, 0, 3)"],
     [setn("a", 3), setn("a", -1), setn("a", 0)])
case("slider", ["n = 1", "f(x) = x^5 - x", "g = Derivative(f, n)", "q = g(2)", "h(x) = g(x) + 1",
                "P = (1, g(1))"],
     [setn("n", 0), setn("n", 2), setn("n", 5), setn("n", 6), setn("n", 3)])
case("slider", ["n = 1", "f(x) = x^3 sin(x)", "g = NDerivative(f, n)", "q = g(2)",
                "h(x) = g(x) + 1"],
     [setn("n", 2), setn("n", 3), setn("n", 0), setn("n", 1)])
case("slider", ["A = (0, 1)", "B = (1, 3)", "C = (2, 7)", "g = Polynomial({A, B, C})", "q = g(3)",
                "h(x) = g(x) - 1", "r = Extremum(g)"],
     [{"action": "move", "label": "B", "x": 1.0, "y": 1.0},
      {"action": "move", "label": "C", "x": 2.0, "y": 2.0}])
# ------------------------------------------------------ roots, integrals, measures
EVERY = [
    "R = Root(g, -2, 0)", "l = Roots(g)", "t = Tangent(1, g)", "A = (1, 2)", "u = Tangent(A, g)",
    "Q = Intersect(g, xAxis)", "B = (1, 1)", "C = ClosestPoint(g, B)", "d = Distance(B, g)",
    "w = TurningPoint(g)", "n = Degree(g)", "o = Coefficients(g)", "cv = Curvature((1, 0), g)",
    "int = Integral(g, 0, 3)", "j = IntegralBetween(g, 0, 3)", "k = NIntegral(g, 0, 3)",
    "tra = TrapezoidalSum(g, 0, 3, 4)", "left = LeftSum(g, 0, 3, 4)",
    "rect = RectangleSum(g, 0, 3, 4, 0.5)", "len = Length(g, 0, 3)", "dg = Derivative(g)",
    "nd = NDerivative(g)", "p = Integral(g)", "q = NIntegral(g)", "iv = Invert(g)",
]
# `Min`, `Max` and `Extremum` near a flat extremum, and the upper and lower
# sums at the border of a rectangle: GeoGebra's own searches, which the
# kernel meets for a quadratic only.
QUADRATIC = ["ext = Extremum(g)", "N = Min(g, -2, 0)", "X = Max(g, 0, 2)",
             "up = UpperSum(g, 0, 3, 4)", "low = LowerSum(g, 0, 3, 4)", "as = Asymptote(g)"]
POLYNOMIAL = ["ext = Extremum(g)", "as = Asymptote(g)"]
topic("roots")
for name, source in SOURCES:
    extra = {"derivative": QUADRATIC, "points": QUADRATIC, "integral": POLYNOMIAL}.get(name, [])
    case("roots", source + EVERY + extra, [])
case("roots", ["f(x) = x^3 - 3x", "g = Derivative(f)", "w(x) = x", "P = Intersect(g, w)",
               "Q = Intersect(g, y = x)", "k = OsculatingCircle((1, 0), g)"], [])
case("roots", ["f(x) = sin(2x)", "g = NIntegral(f)", "R = Root(g, 0, 4)", "l = Roots(g)",
               "t = Tangent(1, g)", "Q = Intersect(g, xAxis)", "B = (1, 1)", "C = ClosestPoint(g, B)",
               "n = Degree(g)", "o = Coefficients(g)", "cv = Curvature((1, 0), g)"], [])
# the numeric interval of a sine, while its three numbers move
case("roots", ["f(x) = sin(x)", "a = 0", "b = 1", "c = 4", "g = NIntegral(f, a, b, c)",
               "int = Integral(g, 0, 2)", "d = NDerivative(g)", "l = Length(g, 0.5, 2)",
               "h(x) = g(x) + 1", "P = (2, g(2))"],
     [setn("c", 2), setn("b", 2), setn("a", 1), setn("c", 4)])

# ------------------------------------------------------ chains of calculus commands
topic("chain")
case("chain", ["f(x) = x^5 - x", "g = Derivative(f)", "h = Derivative(g)", "k = Derivative(h)",
               "q = k(2)", "w(x) = k(x) + h(x)", "r = Integral(k, 0, 1)", "l = Roots(k)"], [])
case("chain", ["f(x) = x^2 sin(x)", "g = NDerivative(f)", "h = NDerivative(g)",
               "q = h(2)", "w(x) = h(x) + 1", "R = Root(h, 1, 3)"], [])
case("chain", ["f(x) = x^4 - 2x^2", "g = Derivative(f)", "h = Integral(g)", "k = Derivative(h)",
               "q = h(2)", "r = k(2)", "w(x) = h(x) - f(x)", "v(x) = k(x) - g(x)"], [])
case("chain", ["n = 2000", "f(x) = x^3", "g = Derivative(f, n)", "q = g(2)", "h(x) = g(x) + 1"], [])
case("chain", ["f(x) = x^3", "g = NDerivative(f, 12)", "q = g(2)", "h(x) = g(x) + 1"], [])
case("chain", ["f(x) = x^3 sin(x)", "g = NDerivative(f, 6)", "q = g(2)", "h(x) = g(x) + 1"], [])

# ------------------------------------------------------ copies out of a list
topic("copies")
case("copies", ["f(x) = x^2", "d = Derivative(f)", "l = {d, d}", "g = Element(l, 2)",
                "q = g(3)", "h(x) = g(x) + 1", "r = Integral(g, 0, 3)", "S = Root(g, -5, 5)",
                "P = (1, g(1))", "m = Roots(g)", "t = Tangent(1, g)", "k = NDerivative(g)",
                "u = Length(g, 0, 3)", "b = IsDefined(g)"],
     [{"action": "redefine", "line": "f(x) = x^3"}, {"action": "undo"}, {"action": "redo"}])
case("copies", ["a = 1", "f(x) = a x^2", "d = Derivative(f)", "l = {f, d}", "idx = 2",
                "g = Element(l, idx)", "q = g(3)", "h(x) = g(x) + 1", "r = Integral(g, 0, 3)",
                "t = Tangent(1, g)", "u = Length(g, 0, 3)"],
     [setn("idx", 1), setn("idx", 2), setn("a", 3), {"action": "redefine", "line": "f(x) = a x^3"},
      {"action": "undo"}])
case("copies", ["f(x) = x^2 sin(x)", "d = NDerivative(f)", "l = {d, d}", "g = First(l)",
                "k = Element(g, 1)", "q = k(3)", "h(x) = k(x) + 1", "R = Root(k, 1, 3)"], [])
case("copies", ["f(x) = x^3 - 3x", "g = Derivative(f)", "l = Sequence(g(j), j, 1, 5)",
                "m = {g, g}", "n = Length(m)", "o = Element(m, 2)", "q = o(3)",
                "p = Element(Sequence(g(j), j, 1, 3), 2)", "u = Sum({g(1), g(2)})"], [])

# ------------------------------------------------------ transformations of it
topic("transforms")
case("transforms", ["f(x) = x^2", "d = Derivative(f)", "g = Dilate(d, 2)", "q = g(3)",
                    "h(x) = g(x) + 1", "A = (0, 1)", "k = Dilate(d, 3, A)", "r = k(3)",
                    "w(x) = k(x) + g(x)", "s = Roots(k)"],
     [{"action": "redefine", "line": "f(x) = x^3"}])
case("transforms", ["f(x) = x^2 sin(x)", "d = NDerivative(f)", "g = Dilate(d, 2)", "q = g(3)",
                    "h(x) = g(x) + 1", "r = Integral(g, 0, 2)"], [])
case("transforms", ["f(x) = x^3 - 3x", "g = Derivative(f)", "h = Function(g, 0, 3)",
                    "q = h(2)", "k(x) = h(x) + 1", "u = Roots(h)", "P = (1, h(1))",
                    "v = Length(h, 0, 3)", "tx = Text(h)"], [])
case("transforms", ["f(x) = x^3 - 3x", "g = Derivative(f)", "a = 3", "h = If(a > 1, g, x)",
                    "q = h(3)", "k(x) = h(x) + 1", "R = Root(h, -2, 0)", "u = Roots(h)",
                    "P = (1, h(1))"],
     [setn("a", 0), setn("a", 2), setn("a", 1)])
case("transforms", ["f(x) = 6x^2 - 6", "g = Integral(f)", "h = Invert(g)", "q = h(2)",
                    "k(x) = h(x) + 1", "w(x) = Invert(f)"], [])

# ------------------------------------------------------ texts of it
topic("texts")
TEXTS = ["t = Text(g)", "u = FormulaText(g)", "v = LaTeX(g)", "val = Text(g, true)", "o = Coefficients(g)"]
case("texts", ["f(x) = x^3 - 3x", "g = Derivative(f)", *TEXTS, "w = \"q = \" + g(3)"], [])
case("texts", ["f(x) = x^2 sin(x)", "g = NDerivative(f)", *TEXTS, "w = \"q = \" + g(3)"], [])
case("texts", ["f(x) = sin(2x)", "g = NIntegral(f)", *TEXTS, "w = \"q = \" + g(1)"], [])
case("texts", ["f(x) = sin(x)", "a = 0", "b = 1", "c = 4", "g = NIntegral(f, a, b, c)", *TEXTS,
               "w = \"q = \" + g(1)"], [])
case("texts", ["g = Function({0, 4, 1, 2, 3, 4, 5})", *TEXTS, "w = \"q = \" + g(2)"], [])
case("texts", ["g = Function()", *TEXTS, "w = \"q = \" + g(2)"], [])
# a function that reads a function: GeoGebra prints the expanded expression
for name, source in SOURCES[:2]:
    case("texts", source + [
        "h(x) = g(x) + 1", "k(x) = 2 g(x)", "m(x) = g(x + 1)", "t1 = Text(h)", "t2 = Text(h, true)",
        "t3 = Text(h, false)", "t4 = FormulaText(h)", "t5 = LaTeX(h)", "t6 = Text(k)",
        "t7 = FormulaText(k)", "t8 = Text(m)", "t9 = LaTeX(m)", "t10 = Text(g(3) + 1)",
        "t11 = FormulaText(g(3) + 1)", "t13 = Text(Function(g, 0, 3))",
    ], [])
case("texts", ["g(x) = 3x^2 - 3", "h(x) = g(x) + 1", "k(x) = 2 g(x)", "m(x) = g(x + 1)",
               "t1 = Text(h)", "t2 = Text(h, true)", "t3 = Text(h, false)", "t4 = FormulaText(h)",
               "t5 = LaTeX(h)", "t6 = Text(k)", "t7 = FormulaText(k)", "t8 = Text(m)",
               "t9 = LaTeX(m)", "t10 = Text(g(3) + 1)", "t11 = FormulaText(g(3) + 1)",
               "t13 = Text(Function(g, 0, 3))"], [])
case("texts", ["a = 2", "f(x) = a x^3 - x", "g = Derivative(f)", "h(x) = g(x) + 1",
               "t1 = Text(g)", "t2 = Text(g, true)", "t3 = Text(h)", "t4 = Text(h, true)",
               "t5 = FormulaText(h)", "t6 = LaTeX(h)", "t7 = Text(g(3))", "t8 = Text(h(3))"],
     [setn("a", -1), setn("a", 0.5)])

# ------------------------------------------------------ updates of the source
topic("updates")
# The dependents follow a slider, a redefinition of the source, undo, redo
# and a round trip through a saved file.
case("updates", ["a = 2", "f(x) = a x^3 - x", "g = Derivative(f)", "q = g(3)", "h(x) = g(x) + 1",
                 "R = Root(g, -5, 5)", "P = (1, g(1))", "l = {g(1), g(2), g(3)}",
                 "int = Integral(g, 0, 3)", "t = Tangent(1, g)", "u = Length(g, 0, 3)",
                 "tx = Text(g)", "ft = FormulaText(h)"],
     [setn("a", -1), setn("a", 0), setn("a", 0.5), {"action": "redefine", "line": "f(x) = a x^4 - x"},
      setn("a", 1), {"action": "undo"}, {"action": "redo"}])
case("updates", ["f(x) = x^3 - 3x", "g = Derivative(f)", "q = g(3)", "h(x) = g(x) + 1",
                 "R = Root(g, -5, 5)", "P = (1, g(1))", "l = {g(1), g(2), g(3)}",
                 "int = Integral(g, 0, 3)", "t = Tangent(1, g)", "u = Length(g, 0, 3)",
                 "v = Roots(g)", "w = Extremum(g)", "k = Dilate(g, 2)", "d = Derivative(g)",
                 "tx = Text(g)", "ft = FormulaText(h)", "nd = NDerivative(g)", "e = Integral(g)",
                 "iv = Invert(g)", "C1 = ClosestPoint(g, P)"],
     [{"action": "redefine", "line": "f(x) = x^4 - 3x^2"}, {"action": "undo"},
      {"action": "reload_ggb"}, {"action": "add", "line": "n = Integral(g, 1, 2)"},
      {"action": "undo"}])
case("updates", ["f(x) = x^3 - 3x", "g = Derivative(f)", "h(x) = g(x) + 1", "k = Dilate(g, 2)",
                 "l = {g, g}", "o = Element(l, 1)", "i = If(true, g, x)", "q = o(3)",
                 "s = i(3)", "tx = Text(g)", "ft = FormulaText(h)", "d = NDerivative(g)",
                 "e = Integral(g)", "iv = Invert(g)"],
     [{"action": "reload_ggb"}, {"action": "redefine", "line": "f(x) = x^4 - x"},
      {"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}])
case("updates", ["a = 2", "f(x) = a sin(x)", "g = NDerivative(f)", "q = g(3)", "h(x) = g(x) + 1",
                 "R = Root(g, 1, 3)", "u = Length(g, 0, 3)", "k = Dilate(g, 2)", "tx = Text(g)",
                 "ft = FormulaText(h)", "d = NIntegral(g)", "l = {g, g}", "o = Element(l, 2)",
                 "w = o(3)"],
     [setn("a", -1), {"action": "reload_ggb"}, {"action": "redefine", "line": "f(x) = a cos(x)"},
      {"action": "undo"}])
case("updates", ["A = (0, 1)", "B = (1, 3)", "C = (2, 7)", "g = Polynomial({A, B, C})", "q = g(3)",
                 "h(x) = g(x) - 1", "R = Root(g, -1, 1)", "int = Integral(g, 0, 3)", "t = Tangent(1, g)",
                 "k = Dilate(g, 2)", "l = {g, g}", "o = Element(l, 1)", "w = o(2)", "tx = Text(g)",
                 "u = Tangent(1, g)"],
     [{"action": "move", "label": "B", "x": 1.0, "y": 1.0}, {"action": "reload_ggb"},
      {"action": "move", "label": "C", "x": 2.0, "y": 2.0}, {"action": "undo"}, {"action": "redo"}])
case("updates", ["f(x) = 6x^2 - 6", "g = Integral(f)", "q = g(3)", "h(x) = g(x) - 1", "R = Root(g, -2, 0)",
                 "int = Integral(g, 0, 3)", "t = Tangent(1, g)", "u = Length(g, 0, 3)",
                 "tx = Text(g)", "ft = FormulaText(h)", "l = {g, g}", "o = Element(l, 2)",
                 "w = o(3)"],
     [{"action": "redefine", "line": "f(x) = 6x^2"}, {"action": "undo"}, {"action": "reload_ggb"}])

# ------------------------------------------------------ coefficients as fractions
# GeoGebra's symbolic polynomial keeps its coefficients as expression trees
# and prints each as the fraction it resolves to (`1 / 3 x³`, `2π x`), as
# its number otherwise (`0.67x`, `0.64x` for `2 / π`): the texts of the
# derivative and the antiderivative, their LaTeX, and chains of them.
topic("fractions")
case("fractions", ["f(x) = x^2 / 3", "g = Derivative(f)", "h = Integral(f)", "k(x) = h(x) + 1",
                  "dd = Derivative(g)", "p = Integral(g)", "td = Text(g)", "th = Text(h)",
                  "uh = LaTeX(h)", "ud = LaTeX(g)", "tk = Text(k)", "tdd = Text(dd)", "tp = Text(p)",
                  "o = Coefficients(h)", "to = Text(o)", "n = Degree(h)", "q = g(2)", "r = h(2)"],
     [])
case("fractions", ["f(x) = x^4 / 5 - 2x^3 / 3", "g = Derivative(f)", "h = Integral(f)",
                  "m(x) = h(x) - f(x)", "td = Text(g)", "th = Text(h)", "uh = LaTeX(h)", "tm = Text(m)",
                  "um = LaTeX(m)", "q = g(1)", "r = h(1)"],
     [])
case("fractions", ["a = 2", "f(x) = (a / 3) x^2", "g = Derivative(f)", "h = Integral(f)",
                  "tg = Text(g)", "th = Text(h)", "uh = LaTeX(h)", "q = g(1)", "r = h(1)"],
     [setn("a", 1), setn("a", 4), setn("a", 0.5)])
case("fractions", ["f(x) = 0.2x^4", "g = Derivative(f)", "h = Integral(f)", "p(x) = x^2 + 0.5x",
                  "dp = Derivative(p)", "ip = Integral(p)", "s(x) = x^2 + x * 0.5", "ds = Derivative(s)",
                  "td = Text(g)", "th = Text(h)", "uh = LaTeX(h)", "tdp = Text(dp)", "tip = Text(ip)",
                  "tds = Text(ds)", "q = g(1)", "r = h(1)"],
     [])
case("fractions", ["f(x) = π x^2", "g = Derivative(f)", "h = Integral(f)", "p(x) = π / 3 x^3",
                  "dp = Derivative(p)", "b2(x) = x^2 / π", "dr = Derivative(b2)", "s(x) = x^2 / 7",
                  "is = Integral(s)", "t(x) = sqrt(2) x^2", "dt = Derivative(t)",
                  "v(x) = 0.333333333333 x^2", "dv = Derivative(v)", "w(x) = x^2 / 0.5",
                  "dw = Derivative(w)", "zz(x) = 3.5 x^2", "iz = Integral(zz)", "u(x) = -x^2 / 4",
                  "du = Derivative(u)", "iu = Integral(u)", "tg = Text(g)", "ug = LaTeX(g)",
                  "th = Text(h)", "uh = LaTeX(h)", "tdp = Text(dp)", "tdr = Text(dr)", "tis = Text(is)",
                  "tdt = Text(dt)", "tdv = Text(dv)", "tdw = Text(dw)", "tiz = Text(iz)",
                  "tdu = Text(du)", "tiu = Text(iu)", "uiu = LaTeX(iu)", "q = g(1)", "r = h(1)"],
     [])
case("fractions", ["f(x) = (x + 1)^9 / 4", "g = Derivative(f)", "h = Integral(f)",
                  "k(x) = x^3 / 6", "dk = Derivative(k)", "ddk = Derivative(dk)", "ik = Integral(k)",
                  "p(x) = x^5 / 120", "dp = Derivative(p)", "ip = Integral(p)",
                  "tg = Text(g)", "th = Text(h)", "uh = LaTeX(h)", "tdk = Text(dk)", "tddk = Text(ddk)",
                  "tik = Text(ik)", "tdp = Text(dp)", "tip = Text(ip)", "q = g(1)", "r = h(1)"],
     [])
case("fractions", ["f(x) = (x + 1)^14 / 4", "g = Integral(f)", "d = Derivative(f)",
                  "h(x) = (2x + 1)^3 / 4", "dh = Derivative(h)", "ih = Integral(h)",
                  "p(x) = (x + 1)^4 / 4", "dp = Derivative(p)", "ip = Integral(p)",
                  "tg = Text(g)", "ug = LaTeX(g)", "td = Text(d)", "tdh = Text(dh)", "tih = Text(ih)",
                  "uih = LaTeX(ih)", "tdp = Text(dp)", "tip = Text(ip)", "q = g(1)", "r = ih(1)"],
     [])

# ------------------------------------------------------ a power above the expansion degree
# A power above `MAX_EXPAND_DEGREE` of a base that is no variable keeps
# `Derivative` on the rule tree of `Derivative.get` (`(11(x + 1)^(11 - 1)) / 4`),
# while the antiderivative expands the polynomial.
topic("powers")
case("powers", ["f(x) = (x + 1)^11 / 4", "g = Derivative(f)", "h = Derivative(f, 2)", "k = NDerivative(f)",
                "m(x) = g(x) + 1", "tg = Text(g)", "ug = LaTeX(g)", "th = Text(h)", "tm = Text(m)",
                "q = g(1)", "r = h(1)", "w = k(1)", "R = Root(g, -2, 0)", "t = Tangent(1, g)"],
     [])
case("powers", ["f(x) = x^3 (x + 1)^11", "g = Derivative(f)", "h(x) = 2(x + 1)^11 - 3(x + 2)^11",
                "k = Derivative(h)", "m(x) = (1 - x)^11", "n = Derivative(m)", "p(x) = (x^2 + 1)^11",
                "q = Derivative(p)", "tg = Text(g)", "ug = LaTeX(g)", "tk = Text(k)", "tn = Text(n)",
                "tq = Text(q)", "v = g(1)", "w = k(1)", "yy = n(1)", "zz = q(1)"],
     [])
case("powers", ["a = 2", "f(x) = (a x)^11", "g = Derivative(f)", "h(x) = 3(x + 1)^11 + 2",
                "k = Derivative(h)", "tg = Text(g)", "ug = LaTeX(g)", "tk = Text(k)", "q = g(1)",
                "r = k(1)"],
     [setn("a", 3), setn("a", 0.5), setn("a", -1)])
case("powers", ["f(x) = If(x < 1, (x + 1)^11, x^2)", "g = Derivative(f)", "h(x) = (x^3 / 3 + 1)^11",
                "k = Derivative(h)", "p(x) = (x + 1)^12 + (x + 1)^11", "q = Derivative(p)",
                "tg = Text(g)", "tk = Text(k)", "uk = LaTeX(k)", "tq = Text(q)", "v = g(1)",
                "w = g(2)", "yy = k(1)", "zz = q(1)"],
     [])

# ------------------------------------------------------ without the CAS
# GeoGebra without a CAS leaves the symbolic derivative of a non-polynomial,
# of a conditional function and of a non-polynomial made by a command
# undefined, and so is everything that reads it.
topic("nocas")
case("nocas", ["f(x) = sin(x)", "g = Derivative(f)", "q = g(3)", "h(x) = g(x) + 1",
               "R = Root(g, 0, 4)", "P = (1, g(1))", "int = Integral(g, 0, 3)", "b = IsDefined(g)",
               "l = Sequence(g(j), j, 1, 3)"], [])
case("nocas", ["f(x) = If(x < 1, x^2, 2x)", "g = Derivative(f)", "q = g(3)", "h(x) = g(x) + 1",
               "R = Root(g, -1, 1)", "d = NDerivative(f)", "w = d(3)", "k(x) = d(x) + 1",
               "U = Root(d, -1, 1)", "t = Tangent(1, d)"], [])
case("nocas", ["f(x) = x^2 sin(x)", "g = NDerivative(f)", "h = Derivative(g)", "q = h(3)",
               "k(x) = h(x) + 1", "R = Root(h, 1, 3)", "w = NDerivative(g)", "v = w(3)"], [])
case("nocas", ["f(x) = sin(x)", "g = Derivative(f)", "h(x) = g(x) + 1", "k = Invert(g)",
               "m = Dilate(g, 2)", "n = Function(g, 0, 3)", "p = Coefficients(g)", "t = Text(g)",
               "u = FormulaText(g)", "v = LaTeX(g)", "l = {g, g}", "o = Element(l, 1)"], [])

# A complex argument evaluates the whole tree of the record.
topic("complex")
case("complex", ["f(x) = x^3 + x", "g = Derivative(f)", "A = g(1 + i)", "W = 2 - i", "B = g(W)",
                 "k(x) = g(x) + 1", "D = k(W)", "e = g((2, 3))", "t = Text(A)", "U = g(W) + 1"],
     [mv("W", 0.5, 2)])

# A function may call one that has no tree of its own: a line, a freehand
# function, a function with no data.
topic("keptcalls")
case("keptcalls", ["f(x) = x^2", "a = Line((0, 0), (1, 2))", "h(x) = f(x) + a(x)", "t = Text(h)",
                   "u = FormulaText(h)", "v = LaTeX(h)", "q = h(3)"], [])
case("keptcalls", ["f(x) = x^2", "g = Function({0, 4, 1, 2, 3})", "h(x) = f(x) + g(x)",
                   "t = Text(h)", "u = FormulaText(h)", "q = h(1)"], [])
case("keptcalls", ["f(x) = x^2", "A = (0, -3)", "B = (2, -1)", "a = Line(A, B)", "b = Line((0, 2), (1, 1))",
                   "e: 2x + 3y = 6",
                   "h(x) = f(x) + a(x)", "k(x) = f(x) - b(x)",
                   "p(x) = f(x) + e(x)",
                   "t = Text(h)", "u = Text(k)", "v = FormulaText(k)", "r = Text(p)"],
     [mv("B", 2, 4)])

# The rules of the inverse functions and of the Lambert W function.
topic("inverserules")
for body in ("asin(x)", "acos(x)", "atanh(x)", "asind(x)", "acosd(x)", "LambertW(x)", "LambertW(x, 0)"):
    case("inverserules", [f"f(x) = {body}", "a = f'(0.5)", "h = NDerivative(f)", "b = h(0.5)",
                          "k = NDerivative(h)", "c = k(0.5)", "d = f''(0.5)", "t = Tangent(0.5, f)", "q = h(2)"], [])
case("inverserules", ["s = 0.5", "f(x) = asin(s x) + 3acos(x^2) - atanh(x / 2)", "g = NDerivative(f)", "a = g(0.5)",
                      "h(x) = LambertW(s x)", "k = NDerivative(h)", "b = k(0.5)", "e = k(0)"],
     [setn("s", 0.25), setn("s", -1)])
case("inverserules", ["f(x) = LambertW(x, -1)", "g = NDerivative(f)", "a = g(-0.25)", "t = Tangent(-0.25, f)",
                      "h(x) = x / 4", "k(x) = LambertW(h(x), -1)", "l = NDerivative(k)", "b = l(-1)"], [])

cases.write()
