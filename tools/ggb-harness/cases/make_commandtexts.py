"""Texts of objects that commands make: the definitions of list commands,
`Slope`, `Tangent`, `NDerivative` and distributions, LaTeX of vectors,
`Mod` and `Div` of lists, calls with square brackets and `gamma(a, b, x)`.
The last two cases record roots of negative numbers next to `i` and a list
of arcs. A complex function (`h(x) = x + i`) is a `GeoSurfaceCartesian2D`,
which the harness has no schema for.
"""

from caselib import Cases, mv, setn

cases = Cases("commandtexts")


def redefine(line):
    return {"action": "redefine", "line": line}


def reject(line):
    return {"action": "reject", "line": line}


RELOAD = {"action": "reload_ggb"}


def texts(*names, parts="vdln"):
    """The texts of objects: value, definition and both in LaTeX."""
    commands = {"v": "Text({})", "d": "Text({}, false)", "l": "FormulaText({})",
                "n": "FormulaText({}, false, true)"}
    return [f"t{part}{name} = {commands[part].format(name)}"
            for name in names for part in parts]


cases.case("lists", [
    "L = {3, 1, 2}",
    "a = First(L, 2)",
    "b = Sort(L)",
    "c = Reverse(L)",
    "d = Join(L, {4})",
    "e1 = Union(L, {4})",
    "h = Unique({1, 1, L(3)})",
    "k = Take(L, 1, 2)",
    "m = Append(L, 5)",
    "o = Intersection(L, {1})",
    "p = Insert(7, L, 2)",
    "q = Frequency({1, 1, L(3)})",
    "r = OrdinalRank(L)",
    "s = Last(L)",
    *texts("a", "b", "c", "d", "e1", "h", "k", "m", "o", "p", "q", "r", "s"),
], [RELOAD, redefine("L = {5, 4, 6, 4}")])

cases.case("numbers", [
    "L = {3, 1, 2}",
    "a = Element(L, 2)",
    "b = IndexOf(2, L)",
    "c = Length(L)",
    "d = Product(L)",
    "e1 = Min(1, L(1))",
    "f = Sum({1, 2, L(1)})",
    "g = Sequence(k^2, k, 1, L(1))",
    *texts("a", "b", "c", "d", "e1", "f", "g"),
], [RELOAD, redefine("L = {4, 2, 3}")])

cases.case("tangents", [
    "f(x) = x^2",
    "A = (1, 1)",
    "B = (2, 3)",
    "g = Tangent(A, f)",
    "h = Tangent(2, f)",
    "k = Line(A, B)",
    "m = Tangent(-1, f)",
    "n = Slope(g)",
    "o = Slope(k)",
    *texts("g", "h", "m", "n", "o"),
    "tvk = Text(k)",
], [mv("A", 2, 1), RELOAD])

cases.case("derivatives", [
    "f(x) = x^3 - x",
    "N = NDerivative(f)",
    "M = NDerivative(f, 2)",
    *texts("N", "M"),
], [redefine("f(x) = x^2"), RELOAD])

cases.case("distributions", [
    "r = 3",
    "a = Normal(0, 1, r - 2)",
    "b = TDistribution(r, 1)",
    "c = InverseNormal(0, 1, r / 6)",
    "d = Normal(0, r, x, true)",
    "g = Exponential(r - 1, x, true)",
    "h = Exponential(r, x, false)",
    "k = Exponential(r + 1, x, true)",
    "m = Exponential(r - 2, x, false)",
    "o = Exponential(r / 6, x, false)",
    *texts("a", "b", "c", "d", "g", "h", "k", "m", "o"),
], [setn("r", 2), RELOAD])

cases.case("gamma", [
    "a = 2",
    "b = gamma(a, 1)",
    "c = gamma(a, 1, 3)",
    "d = gamma(a, 3, 1)",
    "f(x) = gamma(a, 5, x)",
    *texts("b", "c", "d"),
    *texts("f", parts="vl"),
], [setn("a", 3), RELOAD])

cases.case("vectors", [
    "a = 3",
    "v = (1, 2)",
    "u = Vector((a, 4))",
    "A = (1, 1)",
    "B = (2, 3)",
    "w = Vector(A, B)",
    "s = v + u",
    "w2 = (a, 2a)",
    "w3 = (1.5, 2.25)",
    "w4 = (1.5, 2)",
    "r = (1; 30°)",
    "q = 2u",
    "m = -u",
    "p = UnitVector(u)",
    "P = (1.5, 2.5)",
    *texts("v", "u", "w", "s", "w2", "w3", "w4", "r", "q", "m", "p", parts="ln"),
    "tlP = FormulaText(P)",
], [setn("a", 1.5), RELOAD])

cases.case("brackets", [
    "a = 2",
    "q1 = Sequence[k^2, k, 1, a]",
    "q2 = Min[a, 3]",
    "q3 = Sum[{1, 2, a}]",
    "A = (1, 2)",
    "B = Midpoint[A, (3, 4)]",
    "f(x) = sin[a x]",
    "q4 = sqrt[a]",
    "q7 = Min[Max[1, a], 5]",
    "q8 = Max(Min[a, 2], 5) + 1",
    "q9 = Min[a, 2] + 1",
    "t1 = Text(q1, false)",
], [setn("a", 3), RELOAD], )

cases.case("modlists", [
    "L = {1, 2, 3}",
    "a = Mod(7, L(3))",
    "b = Div(7, L(3))",
], [
    reject("m = Mod(L, 2)"),
    reject("m = Div(L, 2)"),
    reject("m = Mod(7, {2, 3, 4})"),
    reject("m = Mod({7, 8}, {2, 3})"),
    reject("m = Div({7, 8}, {2, 3})"),
    reject("m = Div(7, L)"),
])

cases.case("bracketsrejected", [
    "a = 1",
    "f(x) = x^2",
], [
    reject("b = f[2]"),
])

cases.case("complexroot", [
    "a = 25",
    "Q = sqrt(-a) + i",
    "q1 = sqrt(-a)",
    "Q2 = cbrt(-a) + i",
    "Q3 = asin(a / 10) + i",
    "Q4 = ln(-a) + i",
    "Q5 = (-a)^0.5 + i",
    "Q6 = sqrt(a - 30) i",
    "Z = sqrt(-a)",
    "P = 2 sqrt(-a) + i",
    "R = -sqrt(-a) + i",
    "S = sqrt(-a) + sqrt(-a) + i",
    "r = abs(sqrt(-a) + i)",
    "T = (sqrt(-a), 1) + i",
    "U = Element({sqrt(-a)}, 1) + i",
    "V = sqrt(-a) + real(i)",
    "W = nroot(-64, 4) + i",
    "X = acos(a / 10) + i",
    "Y = nroot(-a, 3) + i",
    "N = sqrt(-a)^2 + i",
    "s = real(sqrt(-a) + i)",
    "M = If(a > 0, sqrt(-a)) + i",
    "K = {sqrt(-a) + i}",
    "E = Element({sqrt(-a) + i}, 1)",
    "H = If(a > 0, sqrt(-a) + i)",
    "J = Sequence(sqrt(-k) + i, k, 1, 3)",
    "g(x) = x^2",
    "G = g(sqrt(-a)) + i",
    "f(x) = sqrt(x) + real(i)",
    "b = f(4)",
    "c = f(-4)",
    *texts("Q", "Q3", "V", "W", "Y", "K", "J"),
], [setn("a", 16), RELOAD])

cases.case("arclists", [
    "A = (0, 0)",
    "B = (1, 0)",
    "C = (0, 1)",
    "ar = CircularArc(A, B, C)",
    "L = {ar}",
    "e = Element(L, 1)",
    *texts("e"),
], [mv("B", 2, 0), RELOAD])

cases.write()
