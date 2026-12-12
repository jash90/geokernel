"""Partial derivatives, called integral conditions and explicit line bodies."""

from caselib import Cases, setn

cases = Cases("partialcalculus")

cases.case("derivative", [
    "a = 2", "n = 2",
    "f(u, v) = a u^3 + u v^2",
    "g = Derivative(f, v, 1)", "h = NDerivative(f, u, n)",
    "p = g(2, 3)", "q = h(2, 3)",
    "w(x, y) = x y^2", "k = NDerivative(w, y)", "r = k(2, 3)",
], [setn("a", 3), setn("n", 1), setn("n", 0)])

cases.case("conditional", [
    "a = 0.1234567",
    "b(x) = x > a",
    "f(x) = If(b(x), 1, 2)",
    "i = Integral(f, -1, 1)",
    "j = NIntegral(f, -1, 1)",
], [setn("a", -0.8123456)])

cases.case("nested", [
    "f(x) = If(x < -2, 1, x < 0, 2, If(x < 1, 3, x < 2, 4, 5))",
    "i = Integral(f, -4, 4)",
    "j = NIntegral(f, 4, -4)",
], [])

cases.case("line", [
    "l: y = 2 (x + 1)",
    "f(x) = l(x) + x^2",
    "t = Text(f)",
], [])

cases.write()
