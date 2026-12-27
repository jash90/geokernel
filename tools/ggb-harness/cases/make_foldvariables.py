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
cases.write()
