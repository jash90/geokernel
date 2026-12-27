"""`Sum` and `Product` of an expression with a free variable other than
`x`: the result is a function of that variable (`AlgoFoldExpression`).
"""

from caselib import Cases, setn

cases = Cases("foldvariables")

cases.case("free", [
    "n = 3",
    "g = Sum(t^k, k, 1, n)",
    "a = g(2)",
], [setn("n", 4), setn("n", 0)])

cases.case("product", [
    "m = 2",
    "h = Product(t + k, k, 1, m)",
    "b = h(-3)",
], [setn("m", 3), setn("m", 1)])

# The derivative of a sum or product over a range or of a list of functions:
# `Derivative` of a polynomial, `NDerivative` of the rest.
slope = "foldslope"
cases.case(slope, ["n = 3", "f(x) = Sum(x^k, k, 0, n)", "g(x) = f'(x)", "a = g(2)", "b = g(0)", "h = NDerivative(f)",
                   "c = h(-1.5)", "d = h(0)", "k = NDerivative(h)", "m = k(2)", "t = Tangent(1, f)",
                   "u = Tangent(-1, f)", "q = f'(-2)", "e = f(2)"],
           [setn("n", 4), setn("n", 0), setn("n", 1.5), setn("n", -1)])
cases.case(slope, ["n = 3", "f(x) = Sum(x^k, k, 0, n)", "g = Derivative(f)", "R = Root(f)", "s = Text(g)",
                   "C = Coefficients(f)", "w = Text(f)", "F = Integral(f)"], [setn("n", 4), setn("n", 5)])
cases.case(slope, ["n = 3", "f(x) = Sum((-1)^k x^k / k, k, 1, n)", "E = Extremum(f)"],
           [setn("n", 4), setn("n", 5)])
cases.case(slope, ["n = 3", "f(x) = Sum(sin(k x) / k, k, 1, n)", "g = NDerivative(f)", "a = g(0.5)",
                   "h = NDerivative(g)", "b = h(0.5)", "t = Tangent(0.5, f)", "E = Extremum(f, 0, 1)",
                   "d = Distance((1, 3), f)", "C = ClosestPoint(f, (1, 3))", "k = Curvature((1, f(1)), f)",
                   "s = Text(g)"],
           [setn("n", 5), setn("n", 1)])
cases.case(slope, ["m = 3", "f(x) = Product(x - k, k, 1, m)", "g = NDerivative(f)", "a = g(0.5)", "b = g(2)",
                   "h = NDerivative(g)", "c = h(0.5)", "t = Tangent(0.5, f)", "p = Derivative(f)"],
           [setn("m", 4), setn("m", 1)])
cases.case(slope, ["o(x) = x^2", "r(x) = sin(x)", "s(x) = 2x", "l = {o, r, s}", "f = Sum(l)", "g = NDerivative(f)",
                   "a = g(0.5)", "t = Tangent(0.5, f)", "h = NDerivative(g)", "b = h(0.5)", "n = 2",
                   "p = Sum(l, n)", "q = NDerivative(p)", "c = q(0.5)", "u = Tangent(0.5, p)", "v = Text(q)"],
           [setn("n", 1), setn("n", 3)])
cases.case(slope, ["n = 2", "f(x) = x Sum(x^k / k, k, 1, n)", "g = NDerivative(f)", "a = g(2)",
                   "t = Tangent(2, f)", "r(x) = f(2x + 1)", "s = NDerivative(r)", "b = s(0.5)", "u = Tangent(0.5, r)"],
           [setn("n", 3)])
cases.case(slope, ["n = 3", "f(x) = Sum(Sum(x^(k j), k, 1, j), j, 1, n)", "g = NDerivative(f)", "a = g(1.5)",
                   "t = Tangent(1.5, f)"], [setn("n", 2)])
cases.case(slope, ["f(x) = Sum(x^k / k!, k, 0.5, 3)", "g = NDerivative(f)", "a = g(1.5)", "t = Tangent(1.5, f)",
                   "h(x) = Sum(x^(k / 3), k, 1, 2)", "p = NDerivative(h)", "b = p(-8)", "u = Tangent(-8, h)"], [])
cases.case(slope, ["f(x) = Sum(x^k / k!, k, 0, 150)", "g = NDerivative(f)", "a = g(1)", "t = Tangent(1, f)",
                   "b = f(1)", "h(x) = Sum(x^k / k^2, k, 1, 400)", "c = h'(0.5)", "u = Tangent(0.5, h)"], [])

# The sum of a list of functions inside a larger expression reads x as any function does.
listed = "listslope"
functions = ["g(x) = x^2", "h(x) = x^3", "l = {g, h}"]
cases.case(listed, functions + ["k(x) = x Sum(l)", "t = Tangent(2, k)", "u = NDerivative(k)", "a = u(2)",
                                "p(x) = x^2 Sum(l)", "q = Tangent(1, p)", "r(x) = -Sum(l)", "s = Tangent(1, r)",
                                "v(x) = 1 / Sum(l)", "w = Tangent(1, v)", "c(x) = 2^Sum(l)", "d = Tangent(1, c)"], [])
cases.case(listed, functions + ["k(x) = exp(Sum(l))", "t = Tangent(1, k)", "u = NDerivative(k)", "a = u(1)",
                                "p(x) = sin(Sum(l))", "q = Tangent(1, p)", "r = NDerivative(p)", "b = r(1)"], [])
cases.case(listed, functions + ["f = Sum(l)", "R = Root(f)", "E = Extremum(f)", "I = InflectionPoint(f)",
                                "v = Integral(f, 0, 1)"], [])
cases.case(listed, functions + ["n = 2", "f(x) = Sum(l, n) + 1", "E = Extremum(f)", "t = Tangent(1, f)"],
           [setn("n", 1)])

# An inline list of functions behaves like the same list with a label.
# Read the result and change a dependency of the anonymous list.
edits = [setn("n", 4), setn("n", 1), setn("n", 0), setn("n", 3)]
history = [{"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}]
for call in [
        "Sum(Sequence(x^k, k, 0, n))", "Product(Sequence(x + k, k, 1, n))",
        "Sum(Sequence(sin(k x) / k, k, 1, 5))", "Sum({n x, x^2})",
        "Product({x, n x^2})", "Sum({g, h})", "Product({g, h})"]:
    for head in ["f", "f(x)"]:
        cases.case("inlinelists", ["n = 2", "g(x) = n x", "h(x) = x^2", head + " = " + call,
                                   "a = f(0.5)", "b = f(2)", "d = NDerivative(f)", "c = d(1)",
                                   "t = Tangent(1, f)", "v = Integral(f, 0, 1)"], edits + history)
for call in [
        "Sum(Sequence(x^k, k, 0, n))", "Product(Sequence(x + k, k, 1, n))",
        "Sum({x, n x^2})", "Product({n x, x^2})"]:
    for head in ["f", "f(x)"]:
        cases.case("inlinelists", ["n = 2", head + " = 2 " + call + " + 1", "a = f(2)",
                                   "b = f'(2)", "u = f(0)"], edits + history)
for command in ["First", "Last"]:
    for operand in ["{x, x^2}", "{g, h}", "Sequence(x^k, k, 1, n)"]:
        for head in ["l", "l(x)"]:
            cases.case("inlinelists", ["n = 2", "g(x) = n x", "h(x) = x^2",
                                       f"{head} = {command}({operand})", "a = Length(l)",
                                       "f = Element(l, 1)", "b = f(2)"], edits + history)
for command in ["Sum", "Product"]:
    for operand in ["First({g, h}, n)", "Last({g, h}, n)", "Reverse({g,h})"]:
        cases.case("inlinelists", ["n = 2", "g(x) = n x", "h(x) = x^2",
                                   f"f = {command}({operand})", "u = f(2)"], edits + history)
# AlgoFoldFunctions picks a function class even for a typed empty
# sequence. A bare empty list has no such class.
for command in ["Sum", "Product"]:
    cases.case("inlinelists", ["n = 0", f"f = {command}(Sequence(x^k, k, 1, n))", "u = f(2)"],
               [{"action": "reload_ggb"}] + edits + history)
    cases.case("inlinelists", ["n = 2", f"f = {command}({{}})"], [setn("n", 0)] + history)
    for operand in ["{x, 2}", "{2, x}", "{0x, 1/x}", "{x, 0x}", "{x - 1, x + 1}",
                    "{(x - 1)^2, x + 2}", "{x, x, x}", "{n x, x^2}"]:
        cases.case("inlinelists", ["n = 2", f"f = {command}({operand})", "a = f(0)", "b = f(1)",
                                   "c = f(2)", "d = f'(0)", "e = f'(1)", "t = Text(f)"],
                   [setn("n", 0)] + history)
    for operand in ["l", "{g, h}", "Sequence(x^k, k, 1, 2)"]:
        cases.case("inlinelists", ["n = 2", "g(x) = x + 1", "h(x) = x^2", "l = {g, h}",
                                   f"f = {command}({operand}, n)", "a = f(2)", "d = f'(1)",
                                   "s = Text(f)"],
                   [setn("n", value) for value in [1.5, 1, 0, -1, 3, 2]] + history)
# AlgoFirst/AlgoLast flag an invalid count without clearing a previous
# result. The number of retained elements is observable in FunctionFold.
for take in ["First", "Last"]:
    for fold in ["Sum", "Product"]:
        for initial in [1, 2]:
            script = [f"n = {initial}", "g(x) = n x", "h(x) = x^2",
                      f"f = {fold}({take}({{g, h}}, n))", "u = f(2)"]
            cases.case("retained", script,
                       [setn("n", 4), {"action": "reload_ggb"}, setn("n", 2),
                        setn("n", 0), setn("n", 3)] + history)
            cases.case("retained", script,
                       [setn("n", 4), setn("n", 0)] + history + [setn("n", 1)])
for body in ["(n x) x^2", "(n x) (x + 2)", "(n x) sin(x)", "(0 x) (1/x)",
             "(n + 0) x^2", "(n - n) x^2", "Product({n x, x^2})"]:
    cases.case("retained", ["n = 2", "f(x) = " + body, "u = f(2)", "t = Text(f)"],
               [setn("n", 0)] + history)
# Change the source while a count remains invalid. A fold also sees
# the difference between clearing a list at zero and invalidating it.
for part in ["First", "Last"]:
    for fold in ["Sum", "Product"]:
        call = part + "({g,h}, n)"
        script = ["n = 2", "c = 2", "g(x) = c x", "h(x) = c x^2"]
        base = script + [f"f = {fold}({call})", "u = f(2)"]
        cases.case("retainededits", base,
                   [setn("n", 4), setn("c", 5), {"action": "reload_ggb"},
                    setn("c", 3), setn("n", 1)] + history)
        cases.case("retainededits", base,
                   [setn("n", value) for value in [-1, -0.5, -1, 1.9, 2.9, 3]] + history)
        cases.case("retainededits", script + [f"f = {fold}({call}, 2)", "u = f(2)"],
                   [setn("n", 4), setn("n", 1), setn("n", 4),
                    {"action": "reload_ggb"}, setn("n", 2)] + history)
        cases.case("retainededits", ["m = 3", f"f = {fold}({part}(Sequence(x^k, k, 1, m), 2))",
                                     "u = f(2)"],
                   [setn("m", 1), setn("m", 0), {"action": "reload_ggb"},
                    setn("m", 4), setn("m", 1)] + history)
# The value of a retained function can change even when its slot stays
# identical. Compare both the valid and invalid ranges with current values.
for command in ["Sum", "Product"]:
    for arg in ["{x}", "{a x}", "{x, a x}", "{x^2}"]:
        cases.case("sourceedits", ["a = 2", "A = (1, 2)", "l = {1, 2}",
                                   f"f(x) = {command}({arg})", "u = f(3)", "v = f'(2)"],
                   [setn("a", 5)] + history)
    for part in ["First", "Last"]:
        for initial in [1, 2]:
            lines = [f"n = {initial}", "c = 2", "g(x) = c x", "h(x) = c x^2",
                     f"f = {command}({part}({{g,h}}, n))", "u = f(2)", "v = f'(1)"]
            cases.case("sourceedits", lines,
                       [setn("c", 3), setn("n", 4), setn("c", 5), setn("c", 0),
                        setn("n", 1), setn("c", -1)] + history)
# Does a constant take the function type of a neighbouring element?
# Compare direct and explicitly headed commands with and without a limit.
for command in ["Sum", "Product"]:
    for head in ["f", "f(x)"]:
        for arg in ["{x, 2}, 2", "{2, x}, n", "{g, x^2, 3}", "{g, 3}", "{3, g}",
                    "{g, 3}, n", "{g, x^2, 3}, n", "{g, a}, n", "{x, a}, n",
                    "{g, 3, h}", "{3, g, x^2}", "{x, 2, g}"]:
            cases.case("constantmembers", ["a = 3", "n = 2", "g(x) = a x", "h(x) = x^3"],
                       [{"action": "run", "line": line} for line in
                        [f"{head} = {command}({arg})", "u = f(2)", "v = f'(1)", "s = Text(f)"]]
                       + [setn("a", 4), setn("n", 1), setn("n", 3)] + history)
            cases.cases[-1]["track_live_labels"] = True
# A named list exposes the element type independently of the fold.
# A limited fold still examines all members to choose the result type.
for command in ["Sum", "Product"]:
    for arg in ["{g, 2}", "{2, g}", "{g, a}", "{a, g}", "{g, x^2, 3}", "{x, a}",
                "{2, x}", "{x, 2}", "{x, 2, g}", "{2, a}", "{g, 2a}", "{g, -2}"]:
        cases.case("namedconstants", ["a = 3", "n = 2", "g(x) = a x", "l = " + arg],
                   [{"action": "run", "line": line} for line in
                    [f"f = {command}(l, n)", "u = f(2)", "s = Text(f)",
                     "b = Element(l, 1)", "d = Element(l, 2)"]]
                   + [setn("a", 5), setn("n", 1), setn("n", 3)] + history)
        cases.cases[-1]["track_live_labels"] = True
# Classify all elements before applying the count. Exercise polynomial
# readers and the algorithms that alter the list seen by the fold.
def mixed(topic, setup, body, edits, extra=()):
    base = ["n = 2", "k = 3", "g(x) = x - 1", "h(x) = x^2 - 4"]
    calls = ["f = " + body, "u = f(2)", "d = f'(1)", "t = Text(f)", *extra]
    cases.case(topic, base + setup,
               [{"action": "run", "line": line} for line in calls] + edits + history)
    cases.cases[-1]["track_live_labels"] = True


reload = [{"action": "reload_ggb"}]
for command in ["Sum", "Product"]:
    for items in ["{2, k, g}", "{g, k, h}"]:
        for named in [False, True]:
            setup = [f"l = {items}"] if named else []
            operand = "l" if named else items
            mixed("mixedlimits", setup, f"{command}({operand}, n)",
                  [setn("n", v) for v in [1, 2.9, 3, 4, 0, -0.5, 2]]
                  + reload + [setn("k", 0)])
    for take in ["First", "Last"]:
        mixed("mixedchanges", ["l = {2, k, g}"], f"{command}({take}(l, n))",
              [setn("n", v) for v in [3, 1, 2]] + reload)
    for initial in [1, 2]:
        mixed("mixedchanges", [f"m = {initial}", "l = If(m > 1, {g, k}, {k, 2})"],
              f"{command}(l)", [setn("m", 3 - initial)] + reload + [setn("m", initial)])
    mixed("mixedchanges", ["m = 1", "l = {g, k, h}",
                           "r = {Element(l, m), Element(l, 4 - m)}"],
          f"{command}(r, n)", [setn("m", 2), setn("n", 1), setn("m", 3)] + reload)
    mixed("mixedchanges", ["l = {g, k, h}"], f"{command}(Reverse(l), n)",
          [setn("n", 1), setn("k", 0), setn("n", 3)])
    for items in ["{45°, g}", "{g, 45°}", "{1 / k, g}", "{g, 1 / k}"]:
        mixed("mixedlimits", [], f"{command}({items}, n)",
              [setn("n", 1), setn("k", 0), setn("n", 2), setn("k", 3)])
for args in ["x, k, g", "g, k, h", "k, g, x", "k, 2, g"]:
    mixed("mixedchanges", [], f"Sum({args})", [setn("k", 0)] + reload)
for body in ["Product({g, k, h})", "Product({k, g}, n)", "Product({g, g, k})",
             "Sum({h, k})", "Sum({k x^2, g, 2})"]:
    mixed("mixedroots", [], body, [setn("k", v) for v in [0, -1, 4]]
          + [setn("n", 1)] + reload, ["R = Root(f)", "E = Extremum(f)"])
for operand in ["{g, k}", "{k, g}"]:
    cases.case("mixedroots", ["n = 2", "k = 3", "g(x) = n x", f"l = {operand}",
                              "f = Product(l, 2)", "q(x) = f(x) + g(x)", "u = q(2)"],
               [setn("n", 0), setn("k", 0), setn("n", 3)] + reload + history)
    cases.cases[-1]["track_live_labels"] = True

# Read the selected objects again after the fold changes type. Follow
# both undo steps to distinguish the reopened state from the live one.
undo = {"action": "undo"}
redo = {"action": "redo"}


def retyped(topic, setup, calls, edits):
    for tail in [reload, [setn("k", 5), undo, undo, redo, redo] + reload]:
        cases.case(topic, ["k = 3", "g(x) = x - 1"] + setup,
                   [run(c) for c in calls] + edits + tail)
        cases.cases[-1]["track_live_labels"] = True


def run(line):
    return {"action": "run", "line": line}


def pick(test):
    return f"If({test}, {{g, k}}, {{k, 2}})"


conditional = pick("m > 1")
for cmd in ["Sum", "Product"]:
    for a, b in [(1, 2), (2, 1)]:
        m, flip = f"m = {a}", [setn("m", b)]
        for setup, arg in [([], conditional), ([f"l = {conditional}"], "Reverse(l)"),
                           ([f"l = {conditional}", "r = Reverse(l)"], "r")]:
            retyped("foldoperands", [m] + setup,
                    [f"f = {cmd}({arg})", "u = f(2)"], flip)
        for reader in ["u = f(2) + 1", "v = f'(1) + 1", "w = f''(1)",
                       "u = f * 2", "v = f(k + 1) - k", "w = f(k) + f(2)"]:
            retyped("foldreaders", [m, f"l = {conditional}"],
                    [f"f = {cmd}(l)", reader], flip)
    for a, b in [(2, 3), (3, 2)]:
        retyped("foldoperands", [f"n = {a}", "l = {2, k, g}"],
                [f"f = {cmd}(First(l, n))", "u = f(2)"], [setn("n", b)])
    for control, test, move in [
            ("b = true", "b", "SetValue(b, false)"),
            ("A = (2, 0)", "x(A) > 1", "SetCoords(A, 0, 0)")]:
        retyped("foldselectors", [control, "l = " + pick(test)],
                [f"f = {cmd}(l)", "u = f(2)"], [run(move)])

retyped("foldunrelated",
        ["m = 1", f"l = {conditional}", "s = Segment((0, 0), (4, m))", "P = Point(s)"],
        ["f = Sum(l)", "SetCoords(P, 2, 0.5)"], [setn("m", 2)])
retyped("foldunrelated",
        ["m = 6", "l = " + pick("m > 3"), "A = (0, 0)", "B = (1, 0)"],
        ["f = Sum(l)", "pol = Polygon(A, B, m)", "q = x(F)"],
        [setn("m", 3)])

# The same control can change both a fold and a regular polygon.
# Replacing one of its sides may leave a numeric result that refers to
# another former output. An ordinary endpoint remains live.
for command in ["Sum", "Product"]:
    for reader in ["q = x(F)", "q = y(F)", "q = x(F) + k", "q = x(E)",
                   "h = x(C)", "q = x(F) + x(B)", "q = y(E) + y(F)", "q = x(A)"]:
        cases.case("foldsiblings", ["k = 3", "g(x) = x - 1", "m = 6",
                                    "l = " + pick("m > 3"), "A = (0, 0)", "B = (1, 0)"],
                   [run(f"f = {command}(l)"), run("pol = Polygon(A, B, m)"),
                    run(reader), undo, redo, run("SetCoords(A, 1, 2)"),
                    setn("k", 5), setn("m", 3)] + reload + [setn("k", 3)] + history)
        cases.cases[-1]["track_live_labels"] = True

# A numeric application is saved as a product. A reader of that
# product can change class when the first reader does.
for command in ["Sum", "Product"]:
    for a, b in [(1, 2), (2, 1)]:
        initial = [f"m = {a}", f"l = {conditional}"]
        calls = [f"f = {command}(l)", "u = f(2)"]
        for readers in [["v = u(3)"], ["v = u(3)", "w = v(4)"],
                        ["v = u(3) + f(2)"], ["v = u(k) + 1", "w = v(3) + u(4)"]]:
            retyped("foldchains", initial, calls + readers, [setn("m", b)])
    # Keep a stale First in the same file. The temporary construction
    # can order its readers differently when the other list changes.
    for keep in ["First", "Last"]:
        for order in [False, True]:
            stale = [f"r = {keep}({{g, g}}, h)", f"p = {command}(r)", "q = p(3)"]
            change = [f"l = {conditional}", f"f = {command}(l)", "u = f(2)"]
            extra = (stale + change) if order else (change + stale)
            retyped("foldchains", ["m = 1", "h = 2"], extra,
                    [setn("h", 3), setn("m", 2)])

# A fold consumes the whole literal before it becomes part of a larger
# expression. Both the limit and a numeric member can change later.
for command in ["Sum", "Product"]:
    for items in ["{g, 3}", "{3, g}", "{g, k}", "{k, g}"]:
        for suffix in ["", ", 2", ", n"]:
            for outer in ["2 {}", "1 + {}"]:
                call = outer.format(f"{command}({items}{suffix})")
                cases.case("nestedmixed", ["g(x) = x^2", "k = 3", "n = 2"],
                           [run("f(x) = " + call), run("u = f(2)"), run("v = f(-1)"),
                            run("d = f'(2)"), run("s = Text(f)"), setn("k", -1),
                            setn("n", 1), undo, redo] + reload + [setn("n", 2)])
                cases.cases[-1]["track_live_labels"] = True

def nested(body, n=2, head="f(x)", edits=()):
    cases.case("nestedforms",
               ["g(x) = x^2", "k = 3", f"n = {n}", "L = {g, k}"],
               [run(f"{head} = {body}"), run("u = f(2)"),
                run("v = f(-1)"), run("s = Text(f)")]
               + list(edits) + reload + [setn("n", 2)])
    cases.cases[-1]["track_live_labels"] = True

# Wrapped lists, inline variables and multiple folds.
for body in ["2 Sum(Reverse({g, k}))", "2 Sum(First({g, k}, n))",
             "2 Sum(If(n > 1, {g, k}, {k, g}))", "2 Sum(L, n)",
             "2 Sum({g(x), k})", "2 Sum({g, x})",
             "Sum({g, k}) + Product({k, g}, n)",
             "2 Sum({g, Sum({g, k})})"]:
    nested(body, edits=[setn("k", -1), undo, redo])

# Select the prefix at construction, before it changes on reload.
for items in ["{g, k}", "{k, g}"]:
    for command in ["Sum", "Product"]:
        for n in [0, 1, 1.5, 3]:
            nested(f"2 {command}({items}, n)", n=n)
        nested(f"2 {command}({items}, 1)")

# Function parameters can also shadow a number in the construction.
nested("2 Sum({g, k})", head="f(t)")
nested("2 Sum({g, k})", head="f(k)")

# Redefine a member, then undo, redo and reload.
for edit in ["g(x) = x^3", "k(x) = x + 1"]:
    nested("2 Sum({g, k}, n)", edits=[run(edit), undo, redo])

for command in ["Sum", "Product"]:
    for source in ["{g, k}", "{k, g}", "{g, 3}", "{3, g}", "L"]:
        for outer in ["{}", "2 {}", "{}^2", "1 / {}", "x {}", "-{}"]:
            nested(outer.format(f"{command}({source})"), head="f",
                   edits=[setn("k", 4), undo, redo])

# The XML header can use the variable of g even when the input list
# contains a bound variable of the same name as a number.
def formal(body, var="k", n=2):
    cases.case("nestedparams",
               ["g(x) = x^2", "k = 3", f"n = {n}", "L = {g, k}"],
               [run(f"f({var}) = {body}"), run("u = f(2)"),
                run("s = Text(f)"), setn("k", 5), undo, redo] + reload
               + [setn("k", 4), setn("n", 2)])
    cases.cases[-1]["track_live_labels"] = True


for command in ["Sum", "Product"]:
    for var in ["k", "t"]:
        for term in [var, f"{var} + 1", f"2 {var}", "3"]:
            for prefix in ["2 ", f"{var} + "]:
                formal(f"{prefix}{command}({{g, {term}}})", var)
        formal(f"{var} + {command}({{g, {var}}}, 1)", var)
        formal(f"2 {command}({{{var}, g}}, 2)", var)
    for count in [0, 1, 2, 3]:
        formal(f"2 {command}(L, n)", "x", count)
        formal(f"{command}({{g, k}}, n)^2", "x", count)
    for inner in ["Sum", "Product"]:
        formal(f"2 {command}({{g, {inner}({{g, k}})}})", "x")

# An initially valid count can be invalid at the time of saving.
for command in ["Sum", "Product"]:
    for source in ["{g, k}", "{k, g}", "L", "{g, g}"]:
        for outer in ["2 {}", "1 + {}", "{}^2"]:
            for count in [0, 3]:
                body = outer.format(f"{command}({source}, n)")
                cases.case("nestedlimits",
                           ["g(x) = x^2", "k = 3", "n = 2", "L = {g, k}"],
                           [run("f(x) = " + body), run("u = f(2)"),
                            run("s = Text(f)"), setn("n", count), undo, redo]
                           + reload + [setn("n", 2), undo, redo])
                cases.cases[-1]["track_live_labels"] = True

# Without a number of the former name, t and z can still resolve
# as free variables. Other missing names produce an undefined function.
for line in ["f(v) = Sum({g, 2 v}) + 1", "f(a) = 2 Sum({g, a})",
             "f(k) = 2 Sum({g, k})", "f(theta) = 2 Sum({g, theta})",
             "f(s) = 2 Sum({g, s})", "f(v) = v + Sum({g, 2 v})",
             "f(t) = 2 Sum({g, 2 t})", "f(x) = 2 Sum({g, v})",
             "f(a) = Sum(L) + 1", "f(x) = 2 Sum({g, z})",
             "f = Sum({g(1), Sum({1, 2})}) + 1", "f = 2 Sum({g(1), 3})",
             "f = Sum({g(1), 3}, n) + 1"]:
    cases.case("nestednames", ["g(x) = x^2", "n = 2", "L = {g, 3}"],
               [run(line), run("u = f(2)"), run("s_1 = Text(f)")]
               + reload + [run("g(x) = x^3"), undo, redo] + reload)
    cases.cases[-1]["track_live_labels"] = True

# Invalid counts at a snapshot and during uninterrupted editing differ.
for command in ["Sum", "Product"]:
    for body in ["2 {}({{g, k}}, n)", "{}({{g, k}}, n)",
                 "2 {}(L, n)", "2 {}(First({{g, k}}, n))"]:
        for actions in [[setn("n", 2)], reload, [undo, redo]]:
            cases.case("nestedrecovery",
                       ["g(x) = x^2", "k = 3", "n = 2", "L = {g, k}"],
                       [run("f(x) = " + body.format(command)), run("u = f(2)"),
                        setn("n", 0)] + actions + [setn("n", 1), setn("n", 2)]
                       + reload)
            cases.cases[-1]["track_live_labels"] = True

# Creation with an empty slice or a named, undefined fold.
for command in ["Sum", "Product"]:
    for n in [0, 2]:
        for arg in ["First({g, k}, n)", "Last({g, k}, n)", "First(L, n)",
                    "Last(L, n)", "First({g, g}, n)", "{g, g}, n", "{g, x}, n",
                    "L, n", "{g, k}, n"]:
            cases.case("nestedslices",
                       ["g(x) = x^2", "k = 3", f"n = {n}", "L = {g, k}"],
                       [run(f"f(x) = 2 {command}({arg})"), run("u = f(2)"),
                        setn("n", 1), setn("n", 2), setn("k", -1)] + reload)
            cases.cases[-1]["track_live_labels"] = True
        cases.case("nestedslices",
                   ["g(x) = x^2", "k = 3", f"n = {n}", "L = {g, k}",
                    f"h = {command}(L, n)"],
                   [run("f(x) = 2 h"), run("u = f(2)"), setn("n", 2)] + reload)
        cases.cases[-1]["track_live_labels"] = True

# The first member determines the default class of an empty slice.
# The selected terms determine the class once the slice has members.
for command in ["Sum", "Product"]:
    for n in [0, 1, 3]:
        for arg in ["First({g, k}, n)", "Last({g, k}, n)", "Last(L, n)",
                    "First({k, g}, n)", "Last({k, g}, n)", "First({3, 5}, n)",
                    "Last({g(2), k}, n)"]:
            cases.case("nestedprefixes",
                       ["g(x) = x^2", "k = 3", f"n = {n}", "L = {g, k}"],
                       [run(f"f(x) = 2 {command}({arg})"), run("u = f(2)"),
                        run("s = Text(f)"), setn("n", 2)] + reload + [setn("k", -1)])
            cases.cases[-1]["track_live_labels"] = True

# Numeric members keep their name in a literal or reversed list.
# A copied member prints like a number in Text(f).
for arg in ["{k, g}", "First({k, g}, 2)", "Last({k, g}, 2)",
            "Reverse({g, k})", "If(n > 1, {k, g}, {g, k})", "M",
            "First(M, 2)", "Last(M, 2)", "Reverse(L)", "If(n > 1, M, L)",
            "If(n < 1, M, Reverse(L))", "Join({k}, {g})", "Take(M, 1, 2)"]:
    cases.case("nestedcopies",
               ["g(x) = x^2", "k = 3", "n = 2", "L = {g, k}", "M = {k, g}"],
               [run(f"f(x) = 2 Product({arg})"), run("u = f(2)"), run("s = Text(f)"),
                setn("n", 1), setn("k", -1)] + reload + [setn("k", 4)])
    cases.cases[-1]["track_live_labels"] = True

cases.write()
