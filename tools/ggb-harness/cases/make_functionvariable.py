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

# == commands in the body

PLANE = [
    "A = (1, 2)", "B = (4, 1)", "C = (2, 5)", "n = 3", "l = {2, 1, 4}",
    "g(x) = x^3 - x", "k = Ellipse((-2, 0), (2, 0), B)",
    "c = Circle((0, 0), 2)", "q = Polygon(A, B, C)",
]
LIST_STEPS = [setn("n", 2), redefine("l = {3, 5}"), RELOAD, mv("B", 0, 3)]

for line in [
    "f(x) = x^2 + Element(l, 1)",
    "f(x) = x Length(l)",
    "f(x) = x + Sum(l) / Length(l)",
    "f(x) = x Area(Polygon(A, B, C)) / 2",
    "f(x) = x + Distance(A, Midpoint(B, C))",
    "f(x) = Derivative(g) + 1",
    "f(x) = 2 Derivative(g)",
    "f(x) = Derivative(g)(2)",
    "f(x) = Derivative(x^3) + 1",
    "f(x) = Integral(g) + 3",
    "f(x) = g(x) + Derivative(g)",
    "f(x) = sin(Derivative(g))",
    "f(x) = x + y(Focus(k))",
    "f(x) = If(x > Length(l), 1, x)",
    "f(x) = Sum(x^j, j, 0, Length(l))",
    "f(x) = x Length(Sequence(j, j, 1, n))",
    "f(x) = x Element({1, 2, 3}, n)",
    "f(x) = Function(x^2 / 4 + y(A), -1, 3)",
    "f(x) = Function(x Length(l), 0, 5)",
    "f(t) = t Area(q)",
    "f = 2 Derivative(g)",
    "f = x Length(l)",
]:
    cases.case("listvalues", PLANE + [line, "u = f(2)", *texts("f", parts="v")],
               LIST_STEPS)

# The text of a product of an unnamed number and a variable is not here.
for line in [
    "f(x) = Element(l, 1) x^2 + l(2) x",
    "f(x) = Max(l) - Min(l) x",
    "f(x) = Length({x, 1}) x",
]:
    cases.case("listvalues", PLANE + [line, "u = f(2)"], LIST_STEPS)

for line in [
    "f(x, y) = x y + Area(Polygon(A, B, C))",
    "f(x, y) = Length(l) x + y",
    "f(a, b) = Element(l, 1) a b",
]:
    cases.case("listvalues", PLANE + [line, "u = f(2, 3)"], LIST_STEPS)

cases.case("listvalues", PLANE + [
    "f(x) = x^2 Length(l) + Element(l, 1)",
    "u = f(2)",
    "d(x) = f'(x)",
    "v = d(1)",
    "w = Integral(f, 0, 1)",
    *texts("f", parts="v"),
], [
    redefine("l = {3, 5}"),
    {"action": "undo"},
    {"action": "redo"},
    RELOAD,
    redefine("f(x) = x^2"),
    redefine("f(x) = x^2 Length(l)"),
    {"action": "delete", "label": "l"},
])

# A single command as the complete body has the command's output
# class. Arithmetic outside that call keeps the formal parameters.
cases.topic("heads")
points = ["A = (0, 0)", "B = (1, 2)", "C = (3, 0)"]
history = [{"action": "undo"}, {"action": "redo"}, RELOAD]
for head in ["f(x)", "f(t)", "f(x, y)"]:
    for body, extra in [
            ("Length(l)", ["n = 2", "l = {1, n, 5}"]),
            ("Element(l, 1)", ["l = {2, 7}"]),
            ("Distance(A, B)", []),
            ("Midpoint(A, B)", []),
            ("Line(A, B)", []),
            ("Slope(r)", ["r = Line(A, B)"]),
            ("Segment(A, B)", []),
            ("Circle(A, 2)", []),
            ("FitLine(L)", ["L = {A, B, C}"]),
            ("Area(q)", ["q = Polygon(A, B, C)"]),
            ("Tangent(1, g)", ["g(x) = x^2"]),
    ]:
        cases.case("heads", points + extra + [head + " = " + body],
                   [mv("B", 2, 3)] + history + [{"action": "delete", "label": "f"}] + history)
        cases.cases[-1]["track_live_labels"] = True
for body in ["Length(l) + 1", "1 + Length(l)", "Length(l) x", "sin(2)", "g(2)",
             "Element({x, x^2}, 2)", "Polynomial(A, B, C)"]:
    cases.case("heads", points + ["l = {2, 3}", "g(x) = x^2", "f(x) = " + body, "a = f(3)"],
               [mv("B", 2, 3)] + history)
cases.case("heads", points + ["L = {A, B, C}", "f(x) = Spline(L)"], [mv("B", 2, 3)] + history)
cases.case("heads", points + ["l = {2, 3}", "f(x) = x^2", "u = f(2)"],
           [redefine("f(x) = Length(l)")] + history)
cases.case("heads", points + ["r = Line(A, B)"],
           [reject("f(x) = Length(r)"), reject("f(x) = Mod(x, 3)"), reject("f(x) = Min(x, 2)")])
# The parameter alone does not determine the arity or the output.
for body in ["Element(l, 4)", "Element(eL, 3)", "Length(eL)", "Length(l)", "Max(l)",
             "Min(2, 3)", "Mod(5, 2)", "GCD(2, 4)", "If(n > 0, 3, 5)", "Integral(x^2, 0, 1)"]:
    cases.case("heads", ["n = 2", "l = {1, n, 5}", "eL = {}", "f(x) = " + body, "u = f(3)"],
               [setn("n", -1)] + history)
for head in ["f(x)", "f(y)", "f(x, y)"]:
    for body in ["Integral(g)", "Derivative(g)", "NDerivative(g)"]:
        cases.case("heads", ["n = 2", "g(x) = n x^2", head + " = " + body, "u = f(2)"],
                   [setn("n", 4)] + history)
for body in ["Integral(x^2)", "NIntegral(x^2)", "Derivative(x^2)", "NDerivative(x^2)",
             "Function(x^2, 0, 4)", "If(x > 0, 3, 5)", "Sum(x, x, 1, 3)"]:
    cases.case("heads", ["n = 2", "f(x) = " + body, "u = f(n)"], [setn("n", 4)] + history)
cases.case("heads", ["n = 2", "f(t) = Integral(t^2, 0, 1)", "u = f(n)"], [setn("n", 4)] + history)
cases.case("heads", ["n = 2", "f(t) = Sequence(t, t, 1, n)"], [setn("n", 4)] + history)
cases.case("heads", ["n = 2", "l = {n}", "f(y) = Length(l)"], [setn("n", 4)] + history)
# In a stand-alone command the resolver sees the named slider even
# under a head using its name. An arithmetic expression uses the formal.
for body in ["Element(l, t)", "Min(t, 3)", "Max(2, t)", "Integral(t^2, 0, 1)",
             "Integral(g, 0, t)", "min(2, 3)", "max(l)", "mod(2, 3)", "t + 1", "atan2(1, 2)"]:
    cases.case("heads", ["t = 2", "l = {4, 6, 8}", "g(x) = x^2", "f(t) = " + body, "u = f(3)"],
               [setn("t", 3), setn("t", 1)] + history)
cases.case("heads", ["l = {2, 1, 4}", "f(x) = x^2", "u = f(3)", "d = Derivative(f)", "v = d(1)"],
           [{"action": "run", "line": "f(x) = Length(l)"}, RELOAD])
# CmdIntegral accepts a numeric argument as a constant function.
# Exercise both forms so the command and function-head paths agree.
for body in ["Integral(2, 0, 3)", "Integral(t, 0, 2)", "Integral(t^2, 0, 1)",
             "NIntegral(t, 0, 1)", "Integral(1, 0, t)", "Integral(2, 0, 1, false)",
             "Integral(2, g, 0, 1)", "Integral(2, 1, 0, 1)", "Integral(t)", "Integral(t^2)"]:
    for head in ["f", "f(t)"]:
        cases.case("heads", ["t = 2", "g(x) = x^2", head + " = " + body, "u = f(3)"],
                   [setn("t", 3), setn("t", 1)] + history)
# The boolean fourth argument selects a definite integral. Four
# numbers instead of a flag select a function for NIntegral.
for body in ["Integral(t^2, 0, 1, true)", "Integral(t^2, 0, 1, false)", "Integral(t^2)",
             "Derivative(t^2)", "NIntegral(t^2, 0, 0, 1)", "Integral(t, 0, 1, true)",
             "Integral(g, t)", "NIntegral(t, 0, 1)", "IntegralBetween(t^2, g, 0, 1)",
             "Integral(t^2, g, 0, 1)", "IntegralBetween(g, 1, 0, 1)", "NIntegral(2, 0, 3, 5)",
             "NIntegral(g, 0, 3, 5)", "NIntegral(g, 0, 1, true)", "Integral(g, t^2, 0, 1)",
             "IntegralBetween(t^2, g, 0, 1, true)"]:
    cases.case("heads", ["n = 2", "g(x) = n x^2", "f(t) = " + body, "u = f(3)"],
               [setn("n", 4)] + history)
# Preserve the variable of each calculated function in its value.
for body in ["Integral(t^2)", "Derivative(t^2)", "NDerivative(t^3)", "Integral(g)", "Derivative(g)",
             "Integral(g, t)"]:
    cases.case("heads", ["n = 2", "g(x) = n x^2", "f(t) = " + body, "u = f(3)", "v = Text(f)"],
               [setn("n", 4)] + history)
# The remembered element type of a list survives clearing it.
# ArithmeticTest.sumOfUndefinedFunctionsShouldBeUndefined first
# creates a function list. A list empty from the start has no type.
for initial in ["{}", "{x}", "{x^2}", "{3}", "{(1,2)}", "{x y}", "{true}",
                '{"old"}', "{45°}", "{x, 2}"]:
    for reload_first in [False, True]:
        steps = [{"action": "run", "line": "l = {}"}] if initial != "{}" else []
        if reload_first:
            steps.append(RELOAD)
        cases.case("emptytype", ["l = " + initial], steps + [
            {"action": "run", "line": "f(x) := Element(l, 3)"},
            {"action": "run", "line": "g = Element(l, 3)"}] + history)
        cases.cases[-1]["track_live_labels"] = True
for edits in [["l = {3}", "l = {}"], ["l = {}", "l = {}"], ["SetValue(l, {})"]]:
    cases.case("emptytype", ["l = {x}"],
               [{"action": "run", "line": line} for line in edits + ["f(x) := Element(l, 3)"]] + history)
    cases.cases[-1]["track_live_labels"] = True
cases.case("emptytype", ["n = 2", "l = Sequence(x^k, k, 1, n)"],
           [setn("n", 0), {"action": "run", "line": "f(x) := Element(l, 1)"},
            setn("n", 2), setn("n", 0)] + history)
cases.cases[-1]["track_live_labels"] = True
# A free list can be assigned a value in place. A dependent list
# creates a new object on redefinition and ignores SetValue.
def element_template(script, steps, reads=None, tail=None):
    if reads is None:
        reads = ["f = Element(l, 1)", "g = Element(l, 3)"]
    changes = [({"action": "run", "line": line} if isinstance(line, str) else line)
               for line in steps + reads]
    cases.case("template", script, changes + (history if tail is None else tail))
    cases.cases[-1]["track_live_labels"] = True


for initial in ["{x}", "{x, 2}", "{n x}", "{x, n}", "{h}", "{x, n x}",
                "Sequence(x^k, k, 1, n)"]:
    for change in ["l = {}", "SetValue(l, {})"]:
        element_template(["n = 2", "h(x) = x", "l = " + initial], [change])
for initial in ["{A}", "{u}", "{(x(A),2)}", "{Circle(A,2)}"]:
    element_template(["A = (1,2)", "u = (3,4)", "l = " + initial], ["l = {}"])
for initial in ["{(1,2)}", "{u}", "{true}", "{x y}", "{x, 2}", "{2, x}",
                "{2 + 3, x}", "{n, x}", "{n + 1, x}"]:
    element_template(["u = (3,4)", "n = 2", "l = " + initial], [],
                     ["f = Element(l, 1)", "g = Element(l, 2)", "h = Element(l, 3)"])
for body in ["(k, k)", "k", "k > 1", "2°", "x^k"]:
    expression = "l = Sequence(" + body + ", k, 1, n)"
    for previous in [False, True]:
        script = ["n = 0", "l = {x}" if previous else expression]
        element_template(script, [expression] if previous else [],
                         tail=[setn("n", 2), setn("n", 0)] + history)
element_template(["l = {x}"], ["l = {}", "l = {3}", {"action": "undo"}])
element_template(["l = {x}"], ["l = {}", RELOAD, "l = {3}", "l = {}", RELOAD])
element_template(["n = 1", "l = {true}", "f = Element(l, n)", "g = IsDefined(f)"],
                 [setn("n", 2), setn("n", 1)], [])
element_template(["l = {{1,2}}"], ["l = {}"])
cases.write()
