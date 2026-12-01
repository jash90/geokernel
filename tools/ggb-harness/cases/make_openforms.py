"""The last open forms of the plane commands: loci whose chain moves the
number it reads, list tests in functions, the corners of a text without an
anchor, points a function region reads, refused curve coordinates, and the
kinds of path that `Point(path, number)` and `Distance(point, path)` take.
"""

from caselib import Cases, mv, setn

cases = Cases("openforms")

# == Locus: an optimizer in the chain moves the live number

cases.case("locusoptimum", [
    "a = Slider(0, 6)",
    "A = (1, 0)",
    "B = (3, 0)",
    "s = Segment(A, B)",
    "P = Point(s)",
    "n = Maximize(-(a - x(P))^2, a)",
    "Q = (n, x(P))",
    "l = Locus(Q, P)",
], [mv("B", 4, 1), setn("a", 2)])

cases.case("locusoptimum", [
    "a = Slider(0, 6)",
    "c = Circle((2, 1), 1)",
    "P = Point(c)",
    "n = Minimize((a - x(P))^2, a)",
    "Q = (n, y(P))",
    "l = Locus(Q, P)",
], [setn("a", 1)])

cases.case("locusoptimum", [
    "a = Slider(0, 6)",
    "t = Slider(1, 3)",
    "n = Minimize((a - t)^2, a)",
    "Q = (n, t)",
    "l = Locus(Q, t)",
], [setn("t", 2), setn("a", 1)])

# The optimum does not depend on the mover: its update leaves the chain.
cases.case("locusoptimum", [
    "a = Slider(0, 6)",
    "t = Slider(1, 3)",
    "n = Minimize((a - 2)^2, a)",
    "Q = (n + t, t)",
    "l = Locus(Q, t)",
], [setn("t", 2)])

# A number of the objective changes, or a point of the path.
cases.case("locusoptimum", [
    "a = Slider(0, 6)",
    "k = 1",
    "A = (1, 0)",
    "B = (3, 0)",
    "s = Segment(A, B)",
    "P = Point(s)",
    "n = Minimize((a - k x(P))^2, a)",
    "Q = (n, x(P))",
    "l = Locus(Q, P)",
], [setn("k", 2), mv("A", 2, 0), setn("a", 4)])

cases.case("locusoptimum", [
    "a = Slider(0, 6)",
    "k = 1",
    "t = Slider(1, 3)",
    "n = Minimize((a - k t)^2, a)",
    "Q = (n, t)",
    "l = Locus(Q, t)",
], [setn("k", 2), setn("t", 3), setn("k", 1)])

# == Minimize over an optimum: the first trial refreshes the other optimizers

for path in ["PolyLine((0, 0), (4, 0), (4, 3))", "Segment((0, 0), (4, 0))"]:
    cases.case("nestedoptimum", [
        f"g = {path}",
        "P = Point(g)",
        "a = Slider(0, 6)",
        "m = Minimize((a - (x(P) + 1))^2, a)",
        "b = 6",
        "s = Slider(0, b)",
        "q = Minimize((s - 2)^2, s)",
        "k = 1",
        "N = Minimize(k (m - q)^2, P)",
    ], [setn("b", 1.5), setn("k", 2), setn("b", 4)])

cases.case("nestedoptimum", [
    "u = Slider(0, 4)",
    "a = Slider(0, 6)",
    "m = Minimize((a - (u + 1))^2, a)",
    "b = 6",
    "s = Slider(0, b)",
    "q = Minimize((s - 3)^2, s)",
    "k = 1",
    "N = Minimize(k (m - q)^2, u)",
], [setn("b", 2), setn("k", 2)])

# == If(function, any): a list in a function of x

cases.case("listtest", [
    "l = {1, 2, 3}",
    "f(x) = x ∈ l",
    "g(x) = If(x ∈ l, 1, 0)",
    "h(x) = If(x ∈ {1, 4, 9}, x^2, -x)",
    "k(x) = g(x) + h(x)",
    "b = f(2)",
    "d = f(2.5)",
    "n = g(3)",
    "m = h(4)",
    "o = h(5)",
    "p = k(1)",
    "A = (2, g(2))",
], [{"action": "redefine", "line": "l = {4, 5}"}])

# The tested list reads a number, and the function reads both.
cases.case("listtest", [
    "a = 2",
    "l = {a, a + 1, 2a}",
    "f(x) = If(x ∈ l, a, -1)",
    "u = f(2)",
    "v = f(3)",
    "w = f(6)",
    "s = Sum(Sequence(f(i), i, 1, 8))",
], [setn("a", 3), setn("a", 1)])

# A literal with the variable, and the empty list.
cases.case("listtest", [
    "f(x) = If(2 ∈ {x, 1}, 5, 7)",
    "g(x) = If(x ∈ {}, 5, 7)",
    "u = f(2)",
    "v = f(3)",
    "w = g(1)",
], [])

# Lists as operands of the subset signs.
cases.case("listtest", [
    "l = {1, 2, 3}",
    "a = 2",
    "f(x) = If({x, 1} ⊆ l, 1, 0)",
    "g(x) = If(l ⊂ {1, 2, 3, x}, 1, 0)",
    "u = f(2)",
    "v = f(4)",
    "w = g(2)",
    "j = g(4)",
], [])

# == Corner(text, number): the anchor is undefined

TEXT = ["n = 1", "A = (sqrt(n), 0)", "t = Text(\"hi\", A)"]

# From the start of the text, and then not.
cases.case("textanchor", [
    "n = -1",
    "A = (sqrt(n), 0)",
    "t = Text(\"hi\", A)",
    "P = Corner(t, 1)",
    "Q = Corner(t, 3)",
], [setn("n", 4), setn("n", -4), setn("n", 9)])

# Undefined between its placement and the corner.
cases.case("textanchor", TEXT, [
    setn("n", 4),
    setn("n", -1),
    {"action": "add", "line": "P = Corner(t, 1)"},
    {"action": "add", "line": "Q = Corner(t, 3)"},
    setn("n", 9),
])

# The text changes while it has no anchor.
cases.case("textanchor", [
    "n = 4",
    "m = 1",
    "A = (sqrt(n), 1)",
    "t = Text(\"m = \" + m, A)",
    "P = Corner(t, 1)",
    "Q = Corner(t, 3)",
], [setn("n", -1), setn("m", 1000), setn("n", 1)])

# A redefinition of an ancestor makes the drawable anew.
cases.case("textanchor", TEXT + ["P = Corner(t, 1)", "Q = Corner(t, 3)"], [
    setn("n", 4),
    setn("n", -1),
    {"action": "reload"},
    setn("n", 1),
])

# A free anchor, set undefined.
cases.case("textanchor", [
    "A = (2, 1)",
    "t = Text(\"hi\", A)",
    "P = Corner(t, 1)",
    "Q = Corner(t, 3)",
], [
    mv("A", 3, 3),
    {"action": "redefine", "line": "A = (?, ?)"},
])

# == Curve: a rewriting command is no numeric coordinate

cases.case("curvecoordinate", ["a = 2"], [
    {"action": "reject", "line": "k1 = Curve(Simplify(t^2), t, t, 0, 2)"},
    {"action": "reject", "line": "k2 = Curve(t, 1 + Expand((t - a)^2), t, 0, 2)"},
    {"action": "reject", "line": "k3 = Curve(Factor(t^2 - 1), t, t, 0, 2)"},
])

# == Point(path, number) and Distance(point, path), a case for each path

PATHS = [
    "O = (0, 0)",
    "U = (4, 0)",
    "V = (1, 3)",
    "g = Line((0, 0), (2, 1))",
    "r = Ray((1, 0), (2, 1))",
    "s = Segment((1, 0), (3, 1))",
    "c = Circle((1, 1), 2)",
    "w = Ellipse((-1, 0), (1, 0), 2)",
    "h = Hyperbola((-3, 0), (3, 0), 2)",
    "p = Parabola((0, 1), Line((0, -1), (1, -1)))",
    "q = Polygon(O, U, V)",
    "l = PolyLine(O, U, V)",
    "d = CircularArc((0, 0), (2, 0), (0, 2))",
    "k = CircularSector((0, 0), (2, 0), (0, 2))",
]

cases.case("pathparameter", ["t = 0.25"] + PATHS + [
    "C = Curve(u, u^2, u, 0, 2)",
] + [f"P{name} = Point({name}, t)" for name in "grscwhpqldkC"],
    [setn("t", 0.75), setn("t", 1)])

cases.case("pathdistance", ["A = (2, 3)"] + PATHS + [
    "f(x) = x^2 / 4",
    "L = {(1, 1), (4, 4), (0, 5)}",
] + [f"d{name} = Distance(A, {name})" for name in "grscwhpqldkfL"],
    [mv("A", -1, 0.5), mv("A", 0.5, -2)])

# == Text(any, point)

cases.case("textpoint", [
    "a = 2",
    "A = (1, 2)",
    "t1 = Text(a, A)",
    "t2 = Text(A, (2, 2))",
    "f(x) = x^2 + a",
    "t3 = Text(f, A)",
    "t4 = Text({1, a}, A)",
    "t5 = Text(\"x\", A)",
    "t6 = Text(Circle(A, 1), A)",
], [setn("a", 3), mv("A", 3, 1)])

cases.write()
