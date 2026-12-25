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

cases.write()
