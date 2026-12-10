"""Kernel parity: list calls past the end of a matrix, the segment forms of
`Ellipse` and `Hyperbola`, `Last` of a function, inline functions in `Text`,
`Percentile` of an undefined probability,
contingency tables of texts, the variable forms of `Derivative`, texts in
the list commands, parts of texts and walks of `Sequence`, `Zip`, `Insert`
and `Append` over points, lists, booleans and texts.
"""

from caselib import Cases, mv, setn

cases = Cases("kernelparity")

# == lists

# A row index past the end of a matrix, through a list call and `Element`.
cases.case("matrixindex", [
    "m = {{1, 2}, {3, 4}}",
    "a = m(5)",
    "b = Element(m, 5)",
    "c = Element(m, 5, 1)",
    "d = m(5, 1)",
    "e = m(-5)",
    "n = 2",
    "f = m(n)",
    "g = Element(m, n)",
    "r = {{1, 2}, {3, 4, 5}}",
    "h = Element(r, 3)",
    "k = r(3)",
    "t = Text(b)",
    "u = Text(a)",
], [setn("n", 7), setn("n", 1), setn("n", 0)])

# A missing row of a matrix whose elements are objects.
cases.case("matrixobject", [
    "aa = 1",
    "m = {{aa}}",
    "o = m(1, 2)",
    "p = m(2, 1)",
    "q = m(2)",
    "r = m(-2, 1)",
    "n = 1",
    "s = m(n, 1)",
], [setn("aa", 3), setn("n", 2), setn("n", 1)])

# `Last` of a function: only a data function has data.
cases.case("lastfunction", [
    "f(x) = x^2",
    "a = Last(f)",
    "g = Function()",
    "b = Last(g)",
    "l = LineGraph({1, 2, 3}, {4, 5, 6})",
    "c = Last(l)",
], [])

cases.case("lastfunction", [
    "k = 6",
    "l = LineGraph({1, 2, 3}, {4, 5, k})",
    "c = Last(l)",
    "e = LineGraph({}, {})",
    "d = Last(e)",
], [setn("k", -2)])

# == conics

# A segment as the semi-major axis length.
cases.case("conicsegment", [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (0, 3)",
    "D = (0, 8)",
    "s = Segment(C, D)",
    "e = Ellipse(A, B, s)",
    "E = (1, 1)",
    "F = (2, 1)",
    "q = Segment(E, F)",
    "h = Hyperbola(A, B, q)",
], [mv("D", 0, 10), mv("F", 3, 1), mv("D", 0, 4)])

# == texts

# An inline function in `Text`.
cases.case("textinline", [
    "a = 2",
    "A = (1, 1)",
    "t = Text(x^2 + a, A)",
    "u = Text(x^2 + a)",
    "v = Text(x^2 + a, A, true)",
    "w = Text(x^2 + a, A, false, true)",
], [setn("a", 3), mv("A", 2, -1)])

# == statistics

cases.case("percentile", [
    "a = Percentile({4}, 0/0)",
], [])

# Two lists of texts: a contingency table.
cases.case("frequencytext", [
    "f = Frequency({\"a\", \"b\", \"a\", \"c\"}, {\"x\", \"y\", \"x\", \"x\"})",
    "g = Frequency({\"b\", \"a\"}, {\"y\", \"y\"})",
], [])

# == calculus

# The variable of a function under another name.
cases.case("derivativevariable", [
    "f(t) = t^3",
    "d = Derivative(f, t)",
    "e = Derivative(f, t, 2)",
    "g(x) = x^2 + 1",
    "h = Derivative(g, x)",
], [])

# == texts in lists

# Every list command that compares, seeks, removes or counts takes texts.
cases.case("listtexts", [
    "s = Sort({\"é\", \"e\", \"È\", \"Z\", \"a\"})",
    "u = Unique({\"b\", \"a\", \"b\", \"B\"})",
    "f = Frequency({\"b\", \"a\", \"b\"})",
    "i = IndexOf(\"b\", {\"a\", \"b\", \"b\"})",
    "j = IndexOf(\"b\", {\"a\", \"b\", \"b\"}, 3)",
    "r = Remove({\"a\", \"b\", \"c\"}, {\"b\"})",
    "n = Union({\"a\"}, {\"b\", \"a\"})",
    "m = Intersection({\"a\", \"b\"}, {\"b\", \"c\"})",
    "p = Append({\"a\"}, \"b\")",
    "q = Insert(\"x\", {\"a\", \"b\"}, 2)",
    "t = Take({\"a\", \"b\", \"c\"}, 2)",
    "v = Reverse({\"a\", \"b\"})",
    "e = Element({\"a\", \"b\"}, 2)",
    "g = First({\"a\", \"b\"})",
    "h = Last({\"a\", \"b\"}, 1)",
], [])

# A text goes in and a text comes out.
cases.case("textparts", [
    "a = First(\"hello\", 2)",
    "b = Last(\"hello\", 3)",
    "c = Element(\"hello\", 2)",
    "d = First(\"hello\")",
    "e = Last(\"hello\")",
    "k = 2",
    "f = First(\"hello\", k)",
], [setn("k", 4), setn("k", 0)])

# == list walks

# The expression of a walk may give points, lists, booleans and texts.
cases.case("listwalks", [
    "a = Sequence((k, k^2), k, 1, 3)",
    "c = Zip(t, t, {{1}, {2}})",
    "d = Zip(u + w, u, {1, 2, 3}, w, {4, 5})",
    "e = Insert({1, 2}, {5, 6, 7}, 2)",
    "f = Append({(1, 1)}, (2, 2))",
    "g = Append((0, 0), {(2, 2)})",
    "h = Sequence(k > 1, k, 1, 3)",
    "n = 3",
    "l = Sequence(\"x\" + k, k, 1, n)",
], [setn("n", 1), setn("n", 4)])

cases.write()
