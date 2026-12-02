"""Functions of one variable that is not `x`: definitions, texts, variables
named like an object or a constant, calls, dependants, derivatives, conditions,
redefinitions, files and the lines the reference refuses. Also functions of
several variables in other names.
"""

from caselib import Cases, mv, setn

cases = Cases("functionvariable")


def redefine(line):
    return {"action": "redefine", "line": line}


def reject(line):
    return {"action": "reject", "line": line}


RELOAD = {"action": "reload_ggb"}


def texts(*names, parts="vdln"):
    """The texts of functions: value, definition and both with LaTeX."""
    commands = {"v": "Text({})", "d": "Text({}, false)", "l": "FormulaText({})",
                "n": "FormulaText({}, true, true)"}
    return [f"t{part}{name} = {commands[part].format(name)}"
            for name in names for part in parts]


# == definitions

cases.case("define", [
    "f(t) = t^2",
    "g(u) = 2u + 1",
    "h(t) = 5",
    "k(z) = z^2 - z",
    "a = f(3)",
    "b = g(f(2))",
    "c = h(7)",
    "d = k(-1)",
    *texts("f", "g", "h", "k"),
    "s = \"\" + f",
    "n = \"f is \" + f + \" and g is \" + g",
], [])

# Every shape of a right side.
cases.case("bodies", [
    "f(t) = t sin(t)",
    "g(t) = t^2 / (t + 1)",
    "h(t) = sin^2(t) + cos(2t)",
    "k(t) = abs(t) + sqrt(t)",
    "l(t) = t°",
    "m(t) = t!",
    "o(t) = t (t + 1)",
    "p(t) = 2t(3)",
    "q(t) = ℯ^t - π t",
    "r(t) = -t^3 + 1 / t",
    "w(t) = ?",
    *texts("f", "g", "h", "k", "l", "m", "o", "p", "q", "r", "w"),
], [])

# The letters next to the variable.
cases.case("letters", [
    "a = 3",
    "f(t) = at + a",
    "g(t) = tt",
    "h(t) = t2",
    "l(t) = t(t+1)",
    "m(t) = t(2)",
    "o(t) = et",
    "p(t) = πt",
    "q(t) = 3tt",
    *texts("f", "g", "h", "l", "m", "o", "p", "q"),
], [setn("a", -2)])

# The names a variable can have.
cases.case("names", [
    "f(time) = time^2",
    "g(T) = T + 1",
    "h(x1) = x1 + 2",
    "k(A1) = A1 - 1",
    "l(α) = α + 1",
    "m(θ) = sin(θ)",
    "o(sin) = sin + 1",
    "p(p) = p + 1",
    "q(X) = X^2",
    "a = f(2) + g(2) + h(2) + k(2) + l(2) + o(2) + p(2) + q(2)",
    *texts("f", "g", "h", "k", "l", "m", "o", "p", "q"),
], [])

# The variable hides a constant.
cases.case("constants", [
    "f(e) = e^2 + 1",
    "g(i) = i + 1",
    "h(i) = 2i",
    "k(e) = 2e",
    "m(i) = sqrt(i) + e",
    "q(x) = e^x",
    "a = f(2)",
    "b = g(2)",
    "c = h(3)",
    "d = k(3)",
    *texts("f", "g", "h", "k", "m", "q"),
], [])

# The variable hides an object of its name.
cases.case("hides", [
    "c = 1",
    "t = 5",
    "f(t) = c t^2",
    "a = f(t)",
    "g(x) = f(x) + t",
    "h(u) = f(u) + t",
    "b = h(1)",
    *texts("f", "g", "h"),
], [setn("t", 7), setn("t", -2)])

# The object of the variable's name is made later, and is of any type.
cases.case("hidesobject", [
    "q = 1",
    "f(A) = A^2 - 1",
    "A = (1, 2)",
    "g(A) = 3A q",
    "h(P) = P + f(P)",
    "P = A + A",
    "a = g(2)",
    "b = h(2)",
    "c = f(x(A))",
    *texts("f", "g", "h"),
], [mv("A", 4, -2)])

# == what reads a function

cases.case("functions", [
    "f(t) = t^2 + 1",
    "g(x) = f(x) + 1",
    "h(u) = f(u) + u",
    "k(u) = f(f(u))",
    "l(t) = f(t - 1)",
    "a = f(f(2))",
    "b = l(3)",
    *texts("g", "h", "k", "l"),
], [redefine("f(t) = t^3"), redefine("f(v) = v - 1"), redefine("f(x) = 2x")])

cases.case("derivatives", [
    "f(t) = t^3 - 2t",
    "d = Derivative(f)",
    "e2 = Derivative(f, 2)",
    "o = Derivative(d)",
    "p = Derivative(f, t)",
    *texts("d", "e2", "o", "p", parts="vln"),
], [redefine("f(t) = t^2 + t"), redefine("f(u) = u^4")])

cases.case("integrals", [
    "f(t) = 3t^2 + 1",
    "F = Integral(f)",
    "a = Integral(f, 0, 1)",
    "b = NIntegral(f, 0, 2)",
    "N = NDerivative(f)",
    "P = Polynomial(f)",
    "E = Expand(f)",
    "G = Factor(f)",
    "S = Simplify(f)",
    "H = Function(f, 0, 1)",
    *texts("F", "N", parts="vln"),
    *texts("H", parts="v"),
], [redefine("f(t) = t^2 - 4"), redefine("f(u) = u^2 - 1")])

cases.case("copies", [
    "f(t) = t^2 + 1",
    "l = If(true, f, f)",
    "L = {f, f}",
    "m = Element(L, 1)",
    "o = First(L)",
    *texts("L"),
    *texts("m", "o", parts="vln"),
], [redefine("f(t) = t - 3"), redefine("f(u) = 2u")])

cases.case("points", [
    "f(t) = t^2 - 1",
    "B = Min(f, -1, 2)",
    "C = Extremum(f)",
    "D = Root(f, 0.5, 2)",
    "g(u) = u + 1",
    "E = Intersect(f, g, 0)",
    "k = Tangent(1, f)",
    "b = Length(f, 0, 1)",
], [redefine("f(t) = t^2 - 2t")])

cases.case("sequences", [
    "f(t) = t^2 + 1",
    "a = Sequence(f(k), k, 1, 4)",
    "b = Sequence(f(t), t, 1, 4)",
    "c = Sequence(f, t, 1, 2)",
    "d = Zip(f(t), t, {1, 2, 3})",
    "g = Sum(f(k), k, 1, 3)",
    "h = KeepIf(f(t) > 2, t, {0, 1, 2})",
    "l = Iteration(f(t), t, {1}, 2)",
    "m = Curve(f(t), f(2t), t, 0, 1)",
    "n = Curve(f(s), s, s, 0, 1)",
    *texts("c", parts="vl"),
], [redefine("f(t) = 2t"), redefine("f(u) = u - 1")])

# == conditions

cases.case("conditions", [
    "w = 1",
    "f(t) = If(t > 2 w, t, w)",
    "g(t) = If(t < 0, -t, t < w, t^2, 2t)",
    "o(t) = If(0 ≤ t ≤ w, t)",
    "k(t) = t > 2",
    "l(t) = 1 < t < 3",
    "m(t) = t ∈ {1, 2}",
    "p(t) = t < 1 || t > 3",
    "a = f(5)",
    "b = k(3)",
    "c = m(2)",
    *texts("f", "o", parts="v"),
    *texts("k", "l", "m", "p"),
], [])

# == functions of several variables

cases.case("several", [
    "f(a, b) = a + b",
    "g(u, v) = u^2 v",
    "h(y, x) = x - y",
    "k(t, x) = t + x",
    "l(x, t) = x t + 1",
    "o(y, z) = y z",
    "p = f(1, 2)",
    "q = g(2, 3)",
    "r = h(1, 2)",
    "s = k(1, 2)",
    "w = l(2, 3)",
], [])

cases.case("severalhides", [
    "a = 5",
    "w = 1",
    "f(a, b) = a b w",
    "c = f(a, 2)",
    "g(u, v) = a u + v",
    "d = g(1, 2)",
], [setn("a", 3)])

# == redefinitions and files

cases.case("redefine", [
    "f(x) = x^2",
    "g(x) = f(x) + 1",
    "h = 2 f(x)",
    *texts("f", "g", "h"),
], [
    redefine("f(t) = t^3"),
    redefine("f(t) = t^3 + 1"),
    redefine("f(u) = u^3 + 1"),
    redefine("f(x) = x"),
    redefine("g(t) = f(t) + 2"),
])

cases.case("reload", [
    "a = 2",
    "f(t) = a t^2",
    "g(u) = f(u) + u",
    "h(t) = 2 f(t)",
    "d = Derivative(f)",
    "l(t) = If(t > 1, t, a)",
    "o(e) = e^2",
    "p(i) = 2i",
    "t = 4",
    "q(t) = t + a",
    "r = f(t)",
    *texts("f", "g", "h", "o", "p", "q"),
    *texts("d", parts="vln"),
    *texts("l", parts="v"),
], [RELOAD, setn("a", 3), setn("t", 2), redefine("f(v) = v^3"), RELOAD])

cases.case("reloadseveral", [
    "a = 2",
    "f(u, v) = a u + v",
    "g(y, x) = x - y",
    "b = f(1, 2)",
    "c = g(1, 2)",
], [RELOAD, setn("a", 5), RELOAD])

# == refused lines

cases.case("reject", [
    "a = 1",
    "f(t) = t^2",
], [
    reject("g(y) = y^2"),
    reject("g(y) = 3"),
    reject("g(t) = x"),
    reject("g(t) = x + t"),
    reject("g(t) = y"),
    reject("g(x) = t"),
    reject("g(t) = xt"),
    reject("g(t) = abt"),
    reject("g(pi) = pi + 1"),
    reject("g(true) = 1"),
    reject("g(t) = x(t)"),
    reject("g(a, b) = x + a"),
    reject("g(t) = Min(t, 2)"),
    reject("g(t) = Mod(t, 3)"),
    reject("d = Derivative(f, x)"),
    reject("c = Curve(f, t, t, 0, 1)"),
])

cases.write()
