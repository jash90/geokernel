"""Remaining forms of the function group and single-form leftovers of other
groups: `Function()`, `Function(list)` and the commands added after them,
one topic per command form."""

import random

from caselib import Cases, mv, setn

cases = Cases("funcrest")


def case(topic, script, steps=()):
    cases.case(topic, script.split("\n"), list(steps))


def reject(line):
    return {"action": "reject", "line": line}


def bounds(label, lo, hi):
    return {"action": "set_slider_bounds", "label": label, "min": float(lo), "max": float(hi)}


def anim(frames):
    return {"action": "animate", "frames": frames}


# ------------------------------------------------------------- Function()
# The empty data function: defined, without a value anywhere, and usable
# inside other expressions.
cases.topic("emptyfunction")
case("emptyfunction", "f = Function()")
case("emptyfunction", "f = Function()\na = f(1)\ng(x) = f(x) + 1")
case("emptyfunction", "f = Function()\nd = Derivative(f)\ni = Integral(f, 0, 1)")

# --------------------------------------------------------- Function(list)
# The freehand function of `{min, max, y1, y2, ...}`: linear between the
# values at equal steps, undefined outside `[min, max]`.
cases.topic("freehand")
case("freehand", "f = Function({1, 2, 3, 4, 5})")
case("freehand", "l = {1, 2, 3, 1, 5, 7, 9}\nf = Function(l)")
case("freehand", "f = Function({1, 2, 3, 4, 5})\na = f(1.3)\nb = f(2)\nc = f(2.5)")
case("freehand", "f = Function({-2, 4, 1, 5, 2})\nh(x) = 2 f(x)")
# the interval follows a number: reversed, empty and wide again
case("freehand", "n = 4\nl = {0, n, 1, 2, 4, 8}\nf = Function(l)\na = f(1)\nb = f(n)",
     [setn("n", -1), setn("n", 0), setn("n", 10), setn("n", 0.5)])
# fewer than four numbers, an empty list and a list of points are undefined
case("freehand", "f = Function({1, 2, 3})\ng = Function({})\nh = Function({(1, 2), (3, 4), (5, 6), (7, 8)})")
case("freehand", "f = Function({1, 2, 3, (1, 2), 4})")
# the list grows past four elements and shrinks again
case("freehand", "n = 2\nl = Sequence(k^2, k, 0, n)\nf = Function(l)",
     [setn("n", 5), setn("n", 3), setn("n", 1), setn("n", 4)])
# an element becomes undefined and defined again
case("freehand", "a = 1\nl = {-8, 8, 1, 1 / a, 3, 2}\nf = Function(l)", [setn("a", 0), setn("a", 2)])
# what reads a freehand function
case("freehand", "f = Function({-2, 4, 1, 5, 2})\ng = Derivative(f)\ni = Integral(f, 0, 1)")
# the integral sums the steps between the bounds, in either direction, and
# is undefined past the interval
case("freehand", "a = -2\nb = 4\nf = Function({-2, 4, 1, 5, 2, 0, 3})\ni = Integral(f, a, b)",
     [setn("a", -1.5), setn("b", 3.25), setn("a", 3.5), setn("b", 5), setn("b", 1), setn("a", -3),
      setn("a", 0.2), setn("b", 0.3)])
# a number, a function and a second argument are errors
case("freehand", "l = {1, 2, 3, 4}\nf(x) = x",
     [reject("g = Function(3)"), reject("g = Function(f)"), reject("g = Function(l, 2)"),
      reject("g = Function(1, 2)")])

# what else reads a freehand function: it is sampled like any function
cases.topic("freehandreaders")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\nh(x) = 2 f(x)\ni = Integral(h, 0, 1)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\nl = Length(f, 0, 1)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\nt = Tangent(0, f)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\nM = Max(f, 0, 3)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\nr = Root(f, 0, 1)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\ni = Integral(f)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\ni = NIntegral(f, 0, 1)")
case("freehandreaders",
     "f = Function({-2, 4, 1, 5, 2})\ng(x) = 1\ni = IntegralBetween(f, g, 0, 1)")
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\nA = (1, f(1))\nB = (0.5, f(0.5))")
# The numeric intersection with a freehand function.
case("freehandreaders", "f = Function({-2, 4, 1, 5, 2})\ng(x) = x\nS = Intersect(f, g, 0, 3)")

case("freehandintersections",
     "f = Function({-2, 4, 1, 5, 2})\nl: y = 3\nT = Intersect(f, l)")
case("freehandintersections",
     "f = Function({-2, 2, -2, 2})\nO = (0, 0)\nk = Circle(O, sqrt(2))\nQ = Intersect(f, k)")

# --------------------------------------------------------------- Normalize
cases.topic("normalize")
case("normalize", "l = {1, 3, 2}\nr = Normalize(l)\ns = Normalize({(1, 1), (3, 1), (2, 1)})")
case("normalize", "A = (1, -2)\nB = (-3, 4)\nC = (2, 0)\nr = Normalize(A)\ns = Normalize(A, B, C)",
     [mv("A", 2, 4), mv("B", 2, 4)])
case("normalize", "n = 1\nA = (1/n, n)\nB = (0, 0)\nr = Normalize(A, B)\ns = Normalize({n, 1/n, 0})",
     [setn("n", 0), setn("n", -2)])
case("normalize", "r = Normalize({})\ns = Normalize({0, 0})\nt = Normalize({-3})\nu = Normalize({true, false})")
case("normalize", "n = 2\nl = Sequence(k, k, 1, n)\nr = Normalize(l)",
     [setn("n", 0), setn("n", 4)])
case("normalize", "r = Normalize({1, (2, 2), 4})\ns = Normalize({1, true})\nt = Normalize({1, false, 2})")
case("normalize", "A = (1, 2)", [reject("r = Normalize()"), reject("r = Normalize(1)"),
                                 reject("r = Normalize(A, 2)")])
case("normalize", 'r = Normalize({1, 2, true})\ns = Normalize({true, 1})\n'
     'u = Normalize({1, "a"})', [reject("t = Normalize({1, (2, 2)})")])
case("normalize", "r = Normalize({})\ns = Normalize({4, 4, 4})",
     [reject("t = Normalize({(1, 2), 3, (4, 5)})")])

# --------------------------------------------------------------------- SVD
cases.topic("svd")
case("svd", "s = SVD({{1}})\nt = SVD({{-2}})\nu = SVD({{0}})")
case("svd", "s = SVD({{3, 0}, {0, 2}})\nt = SVD({{1, 0}, {0, 4}})")
case("svd", "s = SVD({{3, 4}})\nt = SVD({{3}, {4}})")
case("svd", "s = SVD({{1, 2}, {3, 4}})\nt = SVD({{1, 2, 3}, {4, 5, 6}})")
case("svd", "s = SVD({{1, 2}, {2, 4}, {3, 6}})\nt = SVD({{1, 0}, {0, 1}})\nu = SVD({{0, 0}, {0, 0}})")
case("svd", "n = 2\nl = Sequence({k, 0}, k, 1, n)\ns = SVD(l)",
     [setn("n", 0), setn("n", 1), setn("n", 3)])
case("svd", "s = SVD({})\nt = SVD({{}, {}})\nu = SVD({{1, 2}, {3}})\nv = SVD({1, 2})",
     [reject("r = SVD(1)"), reject("r = SVD({{1}}, {{2}})")])
case("svd", "n = 2\nl = {{1, 2}, Sequence(k + 2, k, 1, n)}\ns = SVD(l)",
     [setn("n", 1), setn("n", 2)])
case("svd", "s = SVD({{1/0}})\nt = SVD({{0/0}})")
case("svd", "s = SVD({{1, 2, 3}, {4, 5, 6}, {7, 8, 9}})")
case("svd", "d = IsDefined(SVD(Sequence(Sequence(sin(i*j), j, 1, 200), i, 1, 200)))")
# Random, rank-deficient and decimal matrices of every shape pin down the
# signs and null-space vectors of the decomposition.
_svd_rng = random.Random("funcrest-svd-random")
_svd_lines = []
for _rows, _cols in [(2, 2), (3, 3), (3, 2), (2, 3), (4, 4), (4, 2), (2, 4), (5, 3), (3, 5),
                     (6, 6), (1, 4), (4, 1)]:
    _mats = [[[str(_svd_rng.randint(-9, 9)) for _ in range(_cols)] for _ in range(_rows)]
             for _ in range(4)]
    _base = [_svd_rng.randint(-5, 5) for _ in range(_cols)]
    _mats.append([[str(_base[j] * (i + 1)) for j in range(_cols)] for i in range(_rows)])
    _mats.append([[str(round(_svd_rng.uniform(-3, 3), 3)) for _ in range(_cols)]
                  for _ in range(_rows)])
    for _m in _mats:
        _rows_text = ", ".join("{" + ", ".join(r) + "}" for r in _m)
        _svd_lines.append("m%d = SVD({%s})" % (len(_svd_lines), _rows_text))
for _k in range(0, len(_svd_lines), 12):
    case("svd", "\n".join(_svd_lines[_k:_k + 12]))
# NaN and infinite entries are decomposed; a row of another length is not
# a matrix
case("svd", "a = SVD({{1/0, 1}, {2, 3}})\nb = SVD({{0/0, 1}, {2, 3}})\nd = SVD({{1, 2}, {3, 1/0}})\n"
     "e = SVD({{-1/0}})\nf = SVD({{1/0, 2}})\ng = SVD({{1/0}, {2}})\nh = SVD({{0, 0, 0}, {0, 0, 0}})\n"
     "i = SVD({{10^300, 0}, {0, 10^(-300)}})\nj = SVD({{0, 1}, {1, 0}})\nk = SVD({{1, 2}, {3, 4, 5}})\n"
     "p = SVD({{0/0, 1}})\nq = SVD({{1}, {0/0}})\nr = SVD({{0/0}, {1}})")
# an entry that becomes infinite or NaN does not stick; an input that is no
# matrix does
case("svd", "n = 1\nl = {{n / (n - 1)}}\ns = SVD(l)", [setn("n", 0), setn("n", 2)])
case("svd", "n = 2\nl = {{sqrt(n - 3), 2}, {3, 4}}\ns = SVD(l)", [setn("n", 4), setn("n", 2), setn("n", 7)])
case("svd", "n = 2\nl = If(n > 0, {{1, 2}, {3, 4}}, {1, 2})\ns = SVD(l)", [setn("n", -1), setn("n", 1)])
case("svd", "n = 2\nl = If(n > 0, {{1, 2}, {3, 4}})\ns = SVD(l)", [setn("n", -1), setn("n", 1)])
case("svd", "n = 2\nl = {{1, 2}, Sequence(k, k, 1, n)}\ns = SVD(l)", [setn("n", 3), setn("n", 2)])
# a constant list whose rows hold only undefined numbers is undefined
# (`AlgebraProcessor.processList`); a dependent one is decomposed
case("svd", "a = SVD({{sqrt(-1)}})\nb = SVD({{0/0, 0/0}, {0/0, 0/0}})\nn = -1\nd = SVD({{sqrt(n)}})\n"
     "e = SVD({{0/0, 0/0}, {0/0, 1}})", [setn("n", 4), setn("n", -1)])
# a locus samples a copy of the construction: a sample with an undefined
# input leaves the live result defined
case("svd", "c = Circle((0, 0), 2)\nA = Point(c)\nm = If(x(A) > 0, {{x(A), 1}, {2, 3}})\ns = SVD(m)\n"
     "Q = (If(IsDefined(s), 1, 0), y(A))\nL = Locus(Q, A)", [mv("A", 1.2, 1.6), mv("A", 2, 0)])

# ------------------------------------------------------------- IsVertexForm
cases.topic("vertexform")
case("vertexform", "f(x) = 4(x + 1)^2 + 3\na = IsVertexForm(f)\nb = IsVertexForm(4(-3/7 + x)^2 + 3/7 + sqrt(2))\nc = IsVertexForm(4(x - 3/7)^2 + 3/7 + sqrt(2))")
case("vertexform", "a = IsVertexForm(x^2)\nb = IsVertexForm(4(-x - 3/7)^2 + 3/7 + sqrt(2))\nc = IsVertexForm((2x + 2)^2 + 3)")
case("vertexform", "a = IsVertexForm((1 - x)^2)\nb = IsVertexForm(x^2 / 3)\nc = IsVertexForm(x^2 + x)\nd = IsVertexForm((x + 1)^(1 + 1))")
case("vertexform", "n = 2\nf(x) = (x+1)^n\ng(x) = n*(x+1)^2\nh(x) = 4*(x+1)^2 + n\na = IsVertexForm(f)\nb = IsVertexForm(g)\nc = IsVertexForm(h)",
     [setn("n", 0), setn("n", 2)])
case("vertexform", "n = 1\nf(x) = (x+1)^2 + 0/n\ng = IsVertexForm(f)\nh = IsVertexForm(Function())",
     [setn("n", 0), setn("n", 2), reject("a = IsVertexForm()"), reject("a = IsVertexForm({1,2})")])
case("vertexform", "l = Line((0, 0), (1, 1))\nv = Line((0, 0), (0, 1))\n"
     "a = IsVertexForm(3)\nb = IsVertexForm(l)\nd = IsVertexForm(v)",
     [reject("s = IsVertexForm(Vector((1, 1)))")])
case("vertexform", "F = (0, 1)\nl: y = -1\nc = Parabola(F, l)\ne = Circle((0, 0), 2)\n"
     "a = IsVertexForm(c)\nb = IsVertexForm(e)", [mv("F", 0, -1), mv("F", 0, 2)])
case("vertexform", "O = (0, 0)\nA = (1, 0)\nB = (0, 1)\ns = Segment(O, A)\nr = Ray(O, A)\n"
     "c = CircularArc(O, A, B)\nd = CircularSector(O, A, B)\nn = 30°\na = IsVertexForm(s)\n"
     "b = IsVertexForm(r)\ne = IsVertexForm(c)\nf = IsVertexForm(d)\ng = IsVertexForm(n)")

# ---------------------------------------------------------------------- If
cases.topic("conditional")
case("conditional",
     "n = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nr = Segment(A, B)\nb = n > 0\ns = If(b, r, Segment(A, C))\nd = Length(s)",
     [setn("n", 0), mv("C", 0, 2), setn("n", 1)])
case("conditional",
     "n = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\ns = If(n > 0, Line(A, B), n < 0, Line(A, C))",
     [setn("n", 0), setn("n", -1), mv("C", 3, 3)])
case("conditional",
     "n = 1\nA = (3, 0)\nB = (0, 3)\nO = (0, 0)\na = CircularArc(O, A, B)\nb = CircularArc(O, B, A)\nc = If(n > 0, a, b)\nd = Length(c)\nP = Point(c, 0.5)",
     [setn("n", -1), mv("A", 0, 0), mv("A", 3, 0), setn("n", 1)])
case("conditional",
     "n = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nD = (0, -3)\np = Polygon(A, B, C)\nq = Polygon(A, B, D)\nr = If(n > 0, p, n < 0, q)\naa = Area(r)",
     [setn("n", 0), setn("n", -1), mv("D", 0, -5), setn("n", 1)])
case("conditional",
     "n = 1\np = Curve(t, t^2, t, 0, 3)\nq = Curve(t, -t^2, t, 0, 3)\nr = If(n > 0, p, q)\nP = Point(r, 0.5)",
     [setn("n", -1), setn("n", 1)])
case("conditional",
     "n = 1\nb = n > 0\na = If(b, true, 5)\nP = If(b, 3, (2, 1))\nq = If(b, {1, 2}, 3)",
     [setn("n", 0), setn("n", 1)])
# The original case 007 moved to the reference-only mixed geometry topic.
cases.counters["conditional"] += 1
case("conditional",
     "a = 2\nt = true\nl = {1, 2}\np = If(a < 3, t, 2)\nq = If(a < 3, 3, a < 4)\nr = If(a < 3, l, 1)",
     [setn("a", 3), setn("a", 4), setn("a", 2)])
case("conditional",
     'n = 1\nb = n > 0\na = If(b, 3, {1, 2})\nP = If(b, (1, 2), 3)\n'
     'c = If(b, 30°, 5)\nd = If(b, 5, 30°)\ne = If(b, "a", 3)\nh = If(b, 3, "a")',
     [setn("n", 0), setn("n", 1)])
case("conditional", "n = 1\na = If(n > 0, 30°, n < 0, 5, 60°)\n"
     "P = If(n > 0, 3, n < 0, {1, 2}, 5)\nQ = If(n > 0, (1, 2), n < 0, 3, (3, 4))",
     [setn("n", -1), setn("n", 0), setn("n", 1)])

# ---------------------------------------------------------------- SlowPlot
cases.topic("slowplot")
case("slowplot", "f(x) = sin(x)\ng = SlowPlot(f)\nu = g(-8)\nv = g(0)")
case("slowplot", "n = 1\nf(x) = n*x\ng = SlowPlot(f, 0)\nh = SlowPlot(f, n + 1)\nu = h(-8)",
     [setn("n", 0), setn("n", -2)])
case("slowplot", "n = 1\nf(x) = x/n\ng = SlowPlot(f)\nu = g(-8)",
     [setn("n", 0), setn("n", 2), reject("s = SlowPlot(3)")])
case("slowplot", "f(x) = sin(x)\ng = SlowPlot(f)\na = 2\nu = g(0)\nv = g(8)")
case("slowplot", "a = 1\nf(x) = sin(x)\ng = SlowPlot(f)\nv = g(0)\nw = g(8)",
     [setn("b", 0.5), setn("b", 1), setn("b", 0)])
case("slowplot", "A = (0, 0)\nB = (2, 2)\nl = Line(A, B)\ng = SlowPlot(l)\n"
     "h = SlowPlot(Line(A, B), 0)\nu = g(-8)\nv = h(-8)",
     [mv("B", 0, 2), mv("B", 2, 4)])
# The slider plays: one frame is a 300th of the interval, rounded to the
# automatic increment 0.001 of a new number while it plays (the stored step
# 0.01 is not used). With the repeat flag it jumps back to 0 past the end, without it
# it stops at 1; a value set by hand is where it goes on from.
case("slowplot", "f(x) = sin(x)\ng = SlowPlot(f)\np = a + 0\nu = g(-4)\nv = g(4)",
     [anim(1), anim(1), anim(150), anim(148), anim(2), anim(1), anim(5)])
case("slowplot", "f(x) = sin(x)\ng = SlowPlot(f, false)\np = a + 0\nv = g(4)",
     [anim(299), anim(1), anim(2), anim(5), setn("a", 0.5), anim(5)])
case("slowplot", "f(x) = x\ng = SlowPlot(f, 1.7)\nh = SlowPlot(f, 0.9)\nk = SlowPlot(f, -1)\n"
     "q = SlowPlot(f, 0 / 0)\np = a + 0\nr = b + 0\ns = c + 0\nt = d + 0",
     [anim(310), anim(1)])
case("slowplot", "f(x) = sin(x)\ng = SlowPlot(f)\np = a + 0",
     [anim(20), setn("a", 0.5), anim(3), setn("a", 0.995), anim(3)])
case("slowplot", "A = (0, 0)\nB = (2, 2)\nl = Line(A, B)\ng = SlowPlot(l, false)\np = a + 0\nu = g(0)",
     [anim(100), mv("B", 0, 2), anim(1), mv("B", 2, 4), anim(250)])
case("slowplot", "n = 1\nf(x) = x / n\ng = SlowPlot(f)\np = a + 0\nu = g(-4)",
     [anim(30), setn("n", 0), anim(30), setn("n", 2), anim(30)])
case("slowplot", "A = (0, 0)\nB = (2, 2)\nl = Line(A, B)\ng = SlowPlot(l, 1)\np = a + 0\nu = g(0)",
     [anim(160), mv("B", 2, 0), anim(160)])
# A reversed interval makes the slider undefined; a frame then sets it by
# the ordered tests of the interval, and the interval recovers.
case("slowplot", "f(x) = x\ng = SlowPlot(f)\np = a + 0\nu = g(-4)",
     [anim(10), bounds("a", 1, 0), anim(1), anim(3), bounds("a", 0, 1), anim(5)])
# The repeat value of an angle is its radians cut to an integer.
case("slowplot", "f(x) = x\nr = 90°\ng = SlowPlot(f, r)\nh = SlowPlot(f, 90°)\n"
     "k = SlowPlot(f, 2)\np = a + 0\nq = b + 0\ns = c + 0",
     [anim(310), anim(1)])

# ---------------------------------------------------------------- Derivative
case("derivative", "n = 0\nk = n/n\nf(x) = x^3 + 1\ng = Derivative(f, k)\nh = NDerivative(f, k)\n"
     "p = Derivative(f, 2147483648)\nq = Derivative(f, 4294967296)\n"
     "r = Derivative(f, -1.5)\ns = Derivative(f, -0.5)", [setn("n", 1), setn("n", 0)])
case("derivative", "n = 0\nk = n/n\nc = Curve(t, t^2, t, 0, 1)\nd = Derivative(c, k)\n"
     "e = NDerivative(c, t, k)\np = Derivative(c, 2147483648)", [setn("n", 1), setn("n", 0)])
cases.cases[-1]["sample_curves"] = True
case("derivative", "f(x) = x^3\nd = Derivative(Curve(t, t^2, t, 0, 1))\n"
     "e = NDerivative(Curve(t^3, t^2, t, 0, 1), t, 2)\nh = Derivative(f, pi)",
     [reject("g = Derivative(f, pi, 2)"),
      reject("g = Derivative(Curve(t, t^2, t, 0, 1), pi, 2)")])
cases.cases[-1]["sample_curves"] = True
case("derivative", "n = 5\ns = Spline(Sequence((k, sin(k)), k, 1, n))\nd = Derivative(s)\ne = NDerivative(s)",
     [setn("n", 260), setn("n", 5)])
cases.cases[-1]["sample_curves"] = True

# ------------------------------------------------------------ long splines
# Splines over exact inputs, so the long systems compare the elimination
# itself: an open spline growing to 260 points and back, a closed one, a
# quartic one that becomes undefined with too few points, and coincident
# points.
cases.topic("splinelong")
case("splinelong", "n = 5\ns = Spline(Sequence((k, Mod(k^2, 7)), k, 1, n))\nd = Derivative(s)\ne = NDerivative(s)",
     [setn("n", 260), setn("n", 5)])
cases.cases[-1]["sample_curves"] = True
case("splinelong", "n = 6\nl = Append(Sequence((k, Mod(k, 3)), k, 0, n), (0, 0))\ns = Spline(l)\nd = Derivative(s)",
     [setn("n", 200), setn("n", 6)])
cases.cases[-1]["sample_curves"] = True
case("splinelong", "n = 6\ns = Spline(Sequence((k, Mod(k, 2)), k, 1, n), 4)\nd = Derivative(s)",
     [setn("n", 120), setn("n", 3), setn("n", 6)])
cases.cases[-1]["sample_curves"] = True
case("splinelong", "A = (1, 1)\nl = {(0, 0), A, (3, 0), (4, 2)}\ns = Spline(l)\nd = Derivative(s)\ne = NDerivative(s)",
     [mv("A", 0, 0), mv("A", 3, 0), mv("A", 1, 1)])
cases.cases[-1]["sample_curves"] = True
# The degree is checked against the number of points of the last solve
# that passed the check (the initial list at creation).
case("splinelong", "n = 5\ns = Spline(Sequence((k, Mod(k^2, 7)), k, 1, n))\nd = Derivative(s)",
     [setn("n", 2), setn("n", 5), setn("n", 4)])
cases.cases[-1]["sample_curves"] = True
case("splinelong", "n = 2\ns = Spline(Sequence((k, k^2), k, 1, n))",
     [setn("n", 3), setn("n", 6)])
cases.cases[-1]["sample_curves"] = True
case("splinelong", "n = 6\ns = Spline(Sequence((k, Mod(k, 2)), k, 1, n), 4)\nd = Derivative(s)",
     [setn("n", 3), setn("n", 6), setn("n", 4)])
cases.cases[-1]["sample_curves"] = True
case("splinelong", "n = 4\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n))\nd = Derivative(s)\ne = NDerivative(s)",
     [setn("n", 3), setn("n", 2), setn("n", 1), setn("n", 4), setn("n", 0)])
cases.cases[-1]["sample_curves"] = True
# A locus over the slider samples a copy: the live spline keeps its own
# remembered point count.
case("splinelong", "a = Slider(2, 4)\ns = Spline(Sequence((k, k^2), k, 1, 6 - a))\nP = Point(s, 0.5)\nO = (0, 0)\nQ = Midpoint(P, O)\nl = Locus(Q, a)",
     [setn("a", 3), setn("a", 4), setn("a", 2.5), setn("a", 2)])
cases.cases[-1]["sample_curves"] = True
# High degrees: the end conditions use factorials computed in 32-bit
# integers, which wrap from 13! on.
case("splinelong", "n = 13\nl0 = Sequence((k, Mod(k, 2)), k, 1, n)\ns = Spline(l0, 13)\nt = Spline(l0, 12)\nu = Spline(l0, 9)",
     [setn("n", 14), setn("n", 13)])
cases.cases[-1]["sample_curves"] = True

# ---------------------------------------- the exceptions of `AlgoSpline`
# After a change of its list, the count of the last accepted solve can admit
# a degree the system of the current list has no room for: the update ends
# with a runtime exception. The free object has its new value by then, the
# spline keeps its solution, and what comes after it in the construction
# waits for the next update that reaches it. That update makes the spline
# undefined.
cases.topic("splinefault")
THREES = "Sequence((k, Mod(k, 3)), k, 1, n)"
SEVENS = "Sequence((k, Mod(k^2, 7)), k, 1, n)"


def fault(step):
    """The step with the exception its update ends with, if any."""
    return dict(step, reference_fault=True)


def run(line):
    return {"action": "run", "line": line}


def spline_case(script, steps):
    case("splinefault", script, steps)
    cases.cases[-1]["sample_curves"] = True


def set_all(*values):
    return [fault(setn("n", v)) for v in values]


# what precedes the spline is updated, what follows it is not
AROUND = f"n = 6\nj = n + 1\nl0 = {THREES}\nq = 2 n\ns = Spline(l0, 5)\nu = 2 n\nd = Derivative(s)\nw = u + 1"
spline_case(AROUND, set_all(3, 3, 6))
spline_case(AROUND, [run(f"SetValue(n, {v})") for v in (3, 3, 6)])
spline_case(AROUND, [run(f"n = {v}") for v in (3, 3, 6)])
# one point has a system without rows, no point a system of negative size
spline_case(f"n = 4\ns = Spline({THREES})\nu = 2 n", set_all(1, 1, 4, 0))
spline_case(f"n = 4\ns = Spline({THREES})\nu = 2 n", set_all(0, 4, 1))
spline_case(f"n = 6\ns = Spline({THREES}, 6)\nt = Spline({SEVENS}, 4)", set_all(4, 2, 2, 6))
# Degree 5 on 4 points repeats a row of the system: it is solved when the
# elimination leaves a rounding residue there and undefined when the row
# cancels, so the last bits of the powers decide.
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nt = Spline({SEVENS}, 5)\nd = Derivative(t)", set_all(4, 6))
spline_case(f"n = 7\ns = Spline({THREES}, 7)\nt = Spline({SEVENS}, 7)", set_all(6, 7))
spline_case(f"n = 9\ns = Spline({THREES}, 6)\nt = Spline({SEVENS}, 6)\nr = Spline(Sequence((k^2, Mod(k, 2)), k, 0, n - 1), 5)",
            set_all(5, 4, 9))
# the first exception ends the update, the next one is that of another spline
MANY = f"n = 6\nl0 = {THREES}\ns = Spline(l0, 5)\nr = Spline(l0, 4)\nt = Spline(l0)\nu = 2 n"
spline_case(MANY, set_all(3, 3, 3, 5, 2, 2, 2))
spline_case(MANY, set_all(2, 2, 2, 2, 6))
# an update that does not reach them leaves the stale objects as they are
spline_case(f"n = 6\nm = 1\ns = Spline({THREES}, 5)\nu = 2 n\nh = n + m\ng = u + 1",
            [fault(setn("n", 3)), fault(setn("m", 2)), fault(setn("m", 2)), fault(setn("n", 3))])
# the degree is a number of its own
spline_case(f"n = 6\nm = 5\ns = Spline({THREES}, m)\nu = 2 n\nv = m + 1",
            [fault(setn("m", 7)), fault(setn("n", 3)), fault(setn("m", 5)), fault(setn("m", 5)),
             fault(setn("m", 3))])
# other free objects than a number
POINT = "A = (6, 0)\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, x(A)), 5)\nu = 2 x(A)"
spline_case(POINT, [fault(mv("A", x, 0)) for x in (3, 3, 6)])
spline_case(POINT, [run(f"SetCoords(A, {x}, 0)") for x in (3, 3, 6)])
spline_case(POINT, [run(f"A = ({x}, 0)") for x in (3, 3, 6)])
LIST = "l0 = {(0, 0), (1, 2), (2, 1), (3, 3)}\ns = Spline(l0)\nu = Length(l0)"
FOUR = "{(0, 0), (1, 2), (2, 1), (3, 3)}"
spline_case(LIST, [run(f"SetValue(l0, {v})") for v in ("{(1, 1)}", "{(1, 1)}", FOUR)])
spline_case(LIST, [run(f"l0 = {v}") for v in ("{(1, 1)}", "{(1, 1)}", FOUR)])
BOOL = "b = true\nn = If(b, 4, 1)\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n))\nu = 2 n"
spline_case(BOOL, [run(f"SetValue(b, {v})") for v in ("false", "false", "true")])
spline_case(BOOL, [run(f"b = {v}") for v in ("false", "false", "true")])
# an undefined spline that throws stays undefined
spline_case(f"b = true\nn = 4\nl0 = If(b, {THREES})\ns = Spline(l0)\nu = 2 n",
            [run("SetValue(b, false)"), run("SetValue(n, 1)"), run("SetValue(b, true)"), run("SetValue(b, true)")])
# a weight function
spline_case(f"n = 6\ns = Spline({THREES}, 5, abs(x) + abs(y))\nu = 2 n", set_all(3, 3, 6))
# new objects and new definitions leave the stale ones alone
spline_case(f"n = 4\nl0 = {THREES}\ns = Spline(l0)\nu = 2 n",
            [run("SetValue(n, 1)"), run("w = n + 1"), run("t = Spline(l0)"), run("UpdateConstruction()"),
             run("SetValue(n, 4)")])
# A count that the degree exceeds after an accepted solve: the next update
# refuses it, also one that keeps every value.
spline_case(f"n = 6\nm = 1\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n m))\nu = 2 n",
            [fault(setn("n", 2)), fault(setn("m", 1)), fault(setn("n", 3))])
spline_case(f"n = 6\nm = 1\ns = Spline({THREES})\nT = Translate(s, (m, 0))",
            [run("SetValue(n, 2)"), run("SetValue(m, 3)"), run("SetValue(n, 2)")])
# A closed list that shrinks to one place twice has no length: the knots
# are 0 / 0 and the curve is defined without a value anywhere.
spline_case("n = 4\nl0 = Append(Sequence((k, Mod(k, 3)), k, 1, n - 1), (1, 1))\ns = Spline(l0)\nd = Derivative(s)",
            set_all(2, 2, 4))
spline_case("a = 1\ns = Spline({(1, 2), (1, a + 1), (a, 2)})\nt = Spline({(1, 2), (1, a + 1), (a, 2), (0, 0)}, 4)",
            [setn("a", 2), setn("a", 1)])

# A locus samples a copy of the construction. The command is refused when a
# spline of the copy throws, and the update of an existing locus ends there.
SAMPLED = ("a = {0}\ns = Spline(Sequence((k, k^2), k, 1, a))\nP = Point(s, 0.5)\nO = (0, 0)\nQ = Midpoint(P, O)"
           "\nu = 2 a")
spline_case(SAMPLED.format(4), [bounds("a", 1, 4), reject("l = Locus(Q, a)"), fault(setn("a", 3)), fault(setn("a", 2))])
spline_case("a = Slider(3, 5)\nm = 0\ns = Spline(Sequence((k, k^2), k, 1, a - m))\nP = Point(s, 0.5)\nO = (0, 0)"
            "\nQ = Midpoint(P, O)\nu = 2 m\nl = Locus(Q, a)\nw = 3 m",
            [fault(setn("a", 5)), fault(setn("m", 2)), fault(setn("m", 2)), fault(setn("m", 0)), fault(setn("a", 4))])
# A definition with readers rebuilds the construction: every spline is a
# new one with the count of its list.
REBUILT = f"n = 6\ns = Spline({THREES})\nu = 2 n\nj = 1\ni = j + 1\nw = i + 1"
spline_case(REBUILT, [fault(setn("n", 2)), fault(setn("n", 6)), {"action": "redefine", "line": "i = j + 2"}, fault(setn("n", 5))])
# What reads the spline: a point of an expression, a number and a length keep
# the values they had when it was defined.
READERS = (f"n = 5\ns = Spline({THREES})\nP = s(0.5)\nx0 = x(P)\nQ = Point(s, 0.5)\nL = Length(s, 0, 1)"
           "\nT = Translate(s, (1, 0))\nb = IsDefined(s)")
spline_case(READERS, [run(f"SetValue(n, {v})") for v in (2, 5, 4)])
spline_case(READERS, [run(f"SetValue(n, {v})") for v in (1, 1, 5)])
spline_case(f"n = 5\ns = Spline({THREES})\nh: y = 1\nI = Intersect(s, h)\nA = (0, 0)\nB = (4, 1)"
            "\nL = Length(s, A, B)\nD = ClosestPoint(s, B)",
            [run(f"SetValue(n, {v})") for v in (2, 5, 4)])
spline_case(f"n = 5\ns = Spline({THREES})\nh: y = 1\nI = Intersect(s, h)\nd = Distance((0, 0), s)\nV = s(0.25) + (1, 1)",
            [run(f"SetValue(n, {v})") for v in (0, 0, 4)])
# objects of other kinds that read the number after the exception
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nT = Translate(s, (n, 0))\nc: x^2 + y^2 = n\nA = (n, 1)\ng: y = n x\nl0 = {{n, 2}}\nl1 = {{n + 1, 2}}\nm = Sum(l0)"
            "\nt1 = \"n\" + n\nV = Vector((n, n))\np = Polygon((0, 0), (n, 0), (0, n))\nb = n > 4", set_all(3, 3, 6))
# undefined points give a curve without values too
spline_case("a = 1\ns = Spline({(0, 0), (1, a), (2, 1), (3, 3)})\nd = Derivative(s)",
            [run("SetValue(a, 1 / 0)"), run("SetValue(a, 2)"), run("SetValue(a, ?)"), run("SetValue(a, 3)")])
# An accepted solve on four points leaves a count that refuses three: there
# is no exception on the way from six to three points then.
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nu = 2 n", set_all(4, 3, 6))
# An input box catches the exception as a wrong text: its number is undefined.
BOX = f"n = 6\ns = Spline({THREES}, 5)\nu = 2 n"
spline_case(BOX, [run("b = InputBox(n)")] + [run(f'SetValue(b, "{v}")') for v in (3, 3, 6)])
spline_case(BOX, [run("b = InputBox(n)"), {"action": "symbolic_input", "label": "b", "on": True}]
            + [{"action": "editor_submit", "label": "b", "text": v} for v in ("3", "3", "6")])
# `SetValue` of a random number updates what reads it. The first spline ends
# the update of `a` before it reaches `n`, which can take the values from 3
# to 6 then.
spline_case(f"a = 6\nr = Spline(Sequence((k, Mod(k, 3)), k, 1, a), 5)\nn = RandomBetween(a, 6)\ns = Spline({THREES}, 5)\nu = 2 n",
            [run("SetValue(a, 3)")] + [run(f"SetValue(n, {v})") for v in (3, 3, 6)])
spline_case(f"a = 6\nr = Spline(Sequence((k, Mod(k, 3)), k, 1, a), 5)\nL = {{a, 6}}\nn = RandomElement(L)\ns = Spline({THREES}, 5)\nu = 2 n",
            [run("SetValue(a, 3)")] + [run(f"SetValue(n, {v})") for v in (3, 3, 6)])
# `UpdateConstruction` computes every algorithm once, in their order, and an
# exception ends it too.
UPDATED = (f"n = 6\ns = Spline({THREES}, 5)\nr = RandomBetween(n, n)\nt = Spline(Sequence((k, Mod(k, 3)), k, 1, r), 5)"
           "\nu = 2 r\nw = 3 n")
spline_case(UPDATED, [run("SetValue(n, 3)")] + [run("UpdateConstruction()")] * 3)
spline_case(UPDATED, [run("SetValue(n, 3)")] + [run("UpdateConstruction(3)")] * 2)
spline_case(f"n = 6\ns = Spline({THREES})\nu = 2 n",
            [run("SetValue(n, 2)"), run("UpdateConstruction()"), run("SetValue(n, 6)")])
# A refused command leaves the object that has its name.
spline_case("a = Slider(1, 4)\nO = (0, 0)\nl = 1",
            [run(line) for line in ("SetValue(a, 4)", "s = Spline(Sequence((k, k^2), k, 1, a))", "P = Point(s, 0.5)",
                                    "Q = Midpoint(P, O)", "l = Locus(Q, a)", "SetValue(a, 3)", "SetValue(a, 1)")])
# `CmdSpline` refuses a degree above the number of points or below 3 when it
# is given one; a list alone always makes a spline.
FEW = f"n = 4\nd = 5\nl0 = {SEVENS}\ns = Spline(l0)\nP = Point(s, 0.5)\nu = 2 n"
spline_case(FEW, [run("t = Spline(l0, d)"), run("t = Spline(l0, 2)"), run("t = Spline(l0, 5, x + y)"), run("t = Spline(l0, d - 1)"),
                  run("SetValue(d, 3)"), run("SetValue(d, 5)")])
spline_case(FEW, [run("SetValue(n, 1)"), run("s = Spline(l0, 3)"), run("t = Spline(l0, 3)"), run("t = Spline(l0)"),
                  run("SetValue(n, 4)")])
spline_case(FEW, [run("t = Length(Spline(l0, d), 0, 1)"), run("t = Derivative(Spline(l0, d))"), run("t = Spline(l0, 3)(0.5)"),
                  run("u = Spline(l0, d)")])
# A list shows the new values of the objects in it, and the old ones of what
# it computes from them.
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nl0 = {{n, n + 1}}\nl1 = {{{{n, 1}}, {{2, n + 1}}}}\nl2 = {{(n, 1), (2, 3)}}\nl3 = {{l0, {{n, 7}}}}"
            "\nA = (n, 1)\nl4 = {A, (1, n)}\nl5 = {-n, n}\nl6 = {n > 4, true}\nl7 = {n, \"a\" + n}\nm = Sum(l0)", set_all(3, 3, 6))
# Other constants in a command that has a reader go into the algorithm that is
# there, and nothing is rebuilt.
spline_case(f"n = 6\ns = Spline({THREES})\nO = (0, 0)\nc = Circle(O, 1)\nr = Radius(c)",
            [run("SetValue(n, 2)"), run("SetValue(n, 6)"), run("c = Circle(O, 2)"), run("SetValue(n, 5)")])
spline_case(f"n = 6\ns = Spline({THREES})\nO = (0, 0)\nh: y = x\na = Distance(O, (1, 1))\nD = ClosestPoint(h, (4, 1))\nb = a + x(D)\ni = b + 1",
            [run("SetValue(n, 2)"), run("SetValue(n, 6)"), run("a = Distance(O, (2, 2))"), run("D = ClosestPoint(h, (5, 1))"),
             {"action": "redefine", "line": "i = b + 2"}])
spline_case(f"n = 6\nl0 = {THREES}\ns = Spline(l0, 4)\nP = Point(s, 0.5)\nt = Spline(l0)\nQ = Point(t, 0.5)",
            [run("SetValue(n, 2)"), run("SetValue(n, 6)"), run("s = Spline(l0, 5)"), run("t = Spline(l0, 4)"),
             run("SetValue(n, 7)")])
# `updateRepaint` of an object that keeps its value is an update of what is
# below it.
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nu = 2 n",
            [run("SetValue(n, 3)"), run("SetColor(n, \"Red\")"), run("SetTooltipMode(n, 1)"), run("SetValue(n, 6)")])
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nu = 2 n",
            [run("SetValue(n, 3)"), run("SetVisibleInView(n, 1, false)"), run("SetValue(n, 6)")])
spline_case(f"n = 6\nb = true\ns = Spline({THREES}, 5)\nu = 2 n",
            [run("SetValue(n, 3)"), run("SetConditionToShowObject(n, b)"), run("SetValue(n, 6)")])
spline_case(f"n = 6\nl0 = {THREES}\ns = Spline(l0, 5)\nu = 2 n",
            [run("SetValue(n, 3)"), run("SetValue(l0, 2)"), run("SetValue(n, 3)")])
# Input boxes of a point and of a list, and a random number out of its range.
spline_case(POINT, [run("b = InputBox(A)")] + [run(f'SetValue(b, "({v}, 0)")') for v in (3, 3, 6)])
spline_case(LIST, [run("b = InputBox(l0)")] + [run('SetValue(b, "(1, 1)")'), run("SetValue(l0, {(1, 1)})"), run(f"SetValue(l0, {FOUR})")])
spline_case(f"a = 6\nr = Spline(Sequence((k, Mod(k, 3)), k, 1, a), 5)\nn = RandomBetween(a, 6)\ns = Spline({THREES}, 5)\nu = 2 n",
            [run("SetValue(a, 3)")] + [run(f"SetValue(n, {v})") for v in (3, 9, 6)])
spline_case(f"n = 6\ns = Spline({THREES}, 5)\nu = 2 n", [run("SetValue(n, n - 3)"), run("SetValue(n, n + 3)")])
# the update of the whole construction with a locus whose copy threw
spline_case("a = Slider(3, 5)\nm = 0\ns = Spline(Sequence((k, k^2), k, 1, a - m))\nP = Point(s, 0.5)\nO = (0, 0)"
            "\nQ = Midpoint(P, O)\nl = Locus(Q, a)\nw = 3 m",
            [run("SetValue(a, 5)"), run("SetValue(m, 2)"), run("UpdateConstruction()"), run("SetValue(m, 0)")])

# ------------------------------------------------------ First(function, n)
# The freehand function as a locus: one point per value of its list, at
# min + step * i, with the function's value there.
cases.topic("freehandpoints")
case("freehandpoints", "n = 2\nf = Function({-2, 4, 1, 5, 2})\nl = First(f, n)",
     [setn("n", 4), setn("n", 1)])
case("freehandpoints", "n = 3\nf = Function({0, 1, 1, 5, 2, 7})\nl = First(f, n)\nm = First(f, 4)\no = First(f, 0)",
     [setn("n", 5), setn("n", -1), setn("n", 2.7), setn("n", 0)])
case("freehandpoints", "a = 0.1\nf = Function({a, 0.7, 1, 5, 2, 7})\nl = First(f, 4)\nm = First(f, 3)",
     [setn("a", 1), setn("a", 0.7), setn("a", 0.3), setn("a", 0.1)])
case("freehandpoints", "n = 4\nl0 = Sequence(k, k, 1, n)\nf = Function(l0)\nl = First(f, 1)\nm = First(f, 2)",
     [setn("n", 3), setn("n", 5), setn("n", 4)])
case("freehandpoints", "f = Function({-1, 1, 0, 1/0, 2})\nl = First(f, 3)\ng(x) = f(x) + 1",
     [reject("m = First(g, 1)"), reject("m = First(x^2, 1)")])
case("freehandpoints", "n = 2\nl = First(Function({-2, 4, 1, 5, 2}), n)\nm = First(Function({0, 1, n, 2, 3}), 3)",
     [setn("n", 3), setn("n", 4), setn("n", 2)])
case("freehandpoints", "l = First(Function({-1, 1, 0, 1/0, 2}), 3)\nm = First(Function({-1, 1, 0, 0/0, 2}), 3)")

cases.write()

cases = Cases("funcrest")
case("conditionalmixed",
     "n = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nr = Segment(A, B)\ng = Line(A, C)\ns = If(n > 0, r, g)",
     [setn("n", -1), setn("n", 1)])
# The segment output of a segment then a line keeps the endpoints it copied
# last (at creation, those of the segment) and takes the line's coefficients;
# readers of the coefficients follow the line, readers of the endpoints and
# the length keep the copy.
case("conditionalmixed",
     "n = -1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nD = (2, 2)\nr = Segment(A, B)\ng = Line(A, C)\n"
     "s = If(n > 0, r, g)\nh = PerpendicularLine(D, s)\nm = Midpoint(s)\nd = Length(s)\nk = Distance(D, s)",
     [mv("B", 5, 1), setn("n", 1), mv("C", 2, 3), setn("n", -1), mv("A", 1, 1), setn("n", 1)])
# A line output copies the coefficients of a selected segment.
case("conditionalmixed",
     "n = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nD = (2, 2)\nr = Segment(A, B)\ng = Line(A, C)\n"
     "s = If(n > 0, g, r)\nh = PerpendicularLine(D, s)",
     [setn("n", -1), mv("B", 3, 3), setn("n", 1), mv("B", 0, 0), setn("n", -1), mv("B", 4, 0)])
# An undefined segment output stays undefined while a line is selected.
case("conditionalmixed",
     "n = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nE = (1, 2)\nr = Segment(A, B)\nq = Segment(A, E)\n"
     "g = Line(A, C)\ns = If(n > 0, r, n > -5, q, n > -9, g)",
     [setn("n", -2), setn("n", -6), setn("n", -10), setn("n", -6), setn("n", 1), setn("n", -6)])
# A segment output copies the coefficients a selected conditional segment
# carries (`GeoSegment.set` calls `GeoLine.set` first).
case("conditionalmixed",
     "n = -1\nm = 1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nD = (2, 2)\nE = (1, 2)\nr = Segment(A, B)\n"
     "q = Segment(A, E)\ng = Line(A, C)\ns = If(n > 0, r, g)\nt = If(m > 0, s, q)\n"
     "h = PerpendicularLine(D, t)\nk = Distance(D, t)\nl = Length(t)",
     [setn("m", -1), setn("m", 1), mv("C", 2, 3), setn("n", 1), setn("n", -1), mv("A", 1, 1),
      setn("m", -1), setn("m", 1)])
cases.write("reference")
