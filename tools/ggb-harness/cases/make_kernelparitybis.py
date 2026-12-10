"""Kernel parity, second part: `Sequence` and `Zip` of objects made by
commands, `Sum` and `Product` of an expression in `x`, the order of near ties
in `Sort`, `IndexOf` of geometric objects and functions, list calls with more
indexes than levels, `Percentile` of an undefined probability and the
variable forms of `Derivative` and `Integral`.
"""

from caselib import Cases, mv, setn

cases = Cases("kernelparitybis")

RELOAD = {"action": "reload_ggb"}


def reject(line):
    return {"action": "reject", "line": line}


# == sequences and zips of objects made by commands

# Circles about a free point, one per value of the variable.
cases.case("objectwalks", [
    "A = (1, 2)",
    "n = 2",
    "l = Sequence(Circle(A, k), k, 1, 3)",
    "c = Sequence(Circle(A, k), k, 1, n, 0.5)",
    "q = Length(Sequence(Circle(A, k), k, 1, 4))",
], [mv("A", -1, 0), setn("n", 3), setn("n", 0), RELOAD])

# Segments, lines and points made by commands.
cases.case("objectwalks", [
    "A = (1, 2)",
    "n = 2",
    "m = Sequence(Segment(A, (k, 0)), k, 1, n)",
    "w = Sequence(Line(A, (k, k + 1)), k, 1, 2)",
    "p = Sequence(Midpoint(A, (k, 0)), k, 1, n)",
    "s = Sum(Sequence(Distance(A, (k, 0)), k, 1, 2))",
], [mv("A", 0, -1), setn("n", 3), RELOAD])

# Zip over a list of numbers and a list of points.
cases.case("objectwalks", [
    "A = (1, 2)",
    "B = (3, 0)",
    "y1 = Zip(Circle(A, r), r, {1, 2})",
    "v = Zip(Segment(P, B), P, {A, (0, 0)})",
    "u = Zip(Circle(P, r), P, {A, B}, r, {1, 2, 3})",
], [mv("A", 2, 2), mv("B", -1, 1), RELOAD])

# A number made through a polygon, and an expression that does not read
# the variable.
cases.case("objectwalks", [
    "A = (0, 0)",
    "B = (4, 0)",
    "a = Sequence(Area(Polygon(A, B, (k, 3))), k, 1, 3)",
    "t = Sequence(Circle(A, B), k, 1, 2)",
], [mv("B", 2, 0), RELOAD])

# == elements of lists of geometric objects

# An element of a list of circles, segments or lines is a copy of it.
cases.case("objectelements", [
    "A = (1, 2)",
    "c = Circle(A, 1)",
    "d = Circle(A, 2)",
    "s = Segment(A, (4, 0))",
    "l = {c, d}",
    "e = Element(l, 2)",
    "r = l(1)",
    "m = {s, Line(A, (0, 0))}",
    "f = Element(m, 1)",
    "g = Element(m, 2)",
], [mv("A", -1, 0), RELOAD])

# A list call of a list of lines and segments.
cases.case("objectelements", [
    "A = (1, 2)",
    "s = Segment(A, (4, 0))",
    "m = {s, Line(A, (0, 0))}",
    "f = m(1)",
    "g = m(2)",
], [mv("A", -1, 0)])

# The same for the elements of a walk.
cases.case("objectelements", [
    "A = (1, 2)",
    "n = 3",
    "l = Sequence(Circle(A, k), k, 1, n)",
    "e = Element(l, 2)",
    "r = Element(l, 3)",
    "m = Sequence(Segment(A, (k, 0)), k, 1, 2)",
    "f = Element(m, 2)",
], [mv("A", -1, 0), setn("n", 2), RELOAD])

# == commands in list literals

# A line or circle made by a command in a list literal.
cases.case("listcommands", [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (0, 3)",
    "g = Line(A, B)",
    "h = Line(A, C)",
    "q = g ∥ {Line(A, B), h}",
    "k = {Circle(A, 2), Circle(B, 1)}",
    "r = Element(k, 2)",
], [mv("B", 3, 1), RELOAD])

# == folds of an expression in x

cases.case("foldvariable", [
    "g(x) = Sum(x^k, k, 1, 3)",
    "h(x) = Product(x + k, k, 1, 2)",
    "a = g(2)",
    "b = h(-1)",
    "n = 3",
    "p(x) = Sum(k x, k, 1, n)",
], [setn("n", 1), setn("n", 4), RELOAD])

# == near ties in Sort

# Neighbours are closer than 1e-8 and compare as equal in the reference;
# texts show the order the keys put them in.
cases.case("sortties", [
    "s = Sort({\"a\", \"b\"}, {1 + 6E-9, 1})",
    "t = Sort({\"a\", \"b\", \"c\"}, {1, 1 + 6E-9, 1 + 1.2E-8})",
    "u = Sort({\"a\", \"b\", \"c\"}, {1 + 1.2E-8, 1, 1 + 6E-9})",
    "v = Sort({\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\"}, {1 + 1.8E-8, 1 + 6E-9, 1 + 3.6E-8, 1, 1 + 2.4E-8, 1 + 1.2E-8, 1 + 3E-8})",
    "w = Sort({\"a\", \"b\", \"c\"}, {(1 + 6E-9, 2), (1, 3), (1, 1)})",
    "y2 = Sort({\"a\", \"b\", \"c\", \"d\"}, {2, 1 + 6E-9, 1, 2 + 6E-9})",
], [])

# The same with labelled numbers, whose construction order breaks the tie.
cases.case("sortties", [
    "a = 1",
    "b = 1 + 6E-9",
    "c = 1 + 1.2E-8",
    "s = Sort({\"a\", \"b\", \"c\"}, {a, b, c})",
    "t = Sort({\"c\", \"a\", \"b\"}, {c, a, b})",
    "u = Sort({b, a})",
    "v = Sort({\"b\", \"a\"}, {b, a})",
], [setn("b", 1 + 3e-9), setn("b", 2)])

# == IndexOf of other kinds

cases.case("indexof", [
    "A = (0, 0)",
    "B = (3, 0)",
    "c = Circle(A, 1)",
    "d = Circle(A, 2)",
    "e = Circle(B, 2)",
    "i = IndexOf(d, {c, d, e})",
    "j = IndexOf(e, {c, d, e, d}, 2)",
    "s = Segment(A, B)",
    "t = Segment(B, A)",
    "k = IndexOf(t, {s, t})",
    "f(x) = x^2",
    "g(x) = x^2 + 1",
    "m = IndexOf(g, {f, g})",
    "v = Vector((1, 2))",
    "o = IndexOf(v, {(1, 2), v})",
    "p = IndexOf(Circle(A, 2), {c, d})",
], [mv("B", 0, 0)])

# == list calls with more indexes than levels

cases.case("listdepth", [
    "l = {1, 2, 3}",
    "a = l(1, 2)",
    "m = {{1, 2}, {3, 4}}",
    "b = m(2, 1, 1)",
    "c = m(1, 2)",
    "t = Text(a)",
    "u = Text(b)",
], [])

# == Percentile of an undefined probability

# The probability is defined when the line runs and undefined after an
# update: one sample gives that sample. With two samples the update throws in
# the reference, which no recording can show.
cases.case("percentileundefined", [
    "n = 2",
    "q = (n - 1) / (2n - 2)",
    "b = Percentile({4}, q)",
], [setn("n", 1), setn("n", 3)])

# With two samples a line that meets an undefined probability is refused.
cases.case("percentileundefined", [
    "n = 1",
    "q = (n - 1) / (2n - 2)",
], [reject("a = Percentile({1, 9}, q)"), reject("c = Percentile({1, 9}, 0/0)")])

# == variable forms of Derivative and Integral

cases.case("derivativevariable", [
    "f(t) = t^3",
    "c = Curve(t, t^2, t, 0, 1)",
    "a = 2",
    "g(x) = x^2",
    "d = Derivative(f, t)",
    "e = Derivative(c, t)",
    "h = Derivative(g, x)",
    "k = Derivative(f, a, 2)",
    "m = Derivative(c, a, 2)",
    "i = Integral(f, t)",
    "j = Integral(g, x)",
], [{"action": "add", "line": "p = Derivative(f, a)"}])

cases.write()
