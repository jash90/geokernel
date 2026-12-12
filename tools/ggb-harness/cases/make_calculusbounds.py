"""Line calls, rule derivatives and conditions applied to function calls."""

from caselib import Cases, setn

cases = Cases("calculusbounds")

cases.case("line", [
    "A = (0, 2)", "B = (1, 2)", "C = (2, 0)",
    "l = Line(A, B)", "m = Line(A, C)",
    "f(x) = l(x)", "g(x) = m(2x)", "u(x) = l(x) + x^2",
    "p = Text(f)", "q = Text(g)", "r = Text(u)",
], [])

cases.case("derivative", [
    "a = 1", "f(x) = (a x^2 + 3)^11", "g = Derivative(f)",
    "h(x) = x^2 ℯ", "k = Derivative(h)", "p = Text(g)", "q = Text(k)",
], [setn("a", 0)])

cases.case("conditional", [
    "a = 0.1234567", "g(x) = x", "b(x) = x > a",
    "f(x) = If(b(g(x)), 1, 2)", "i = Integral(f, -1, 1)",
    "j = NIntegral(f, -1, 1)",
], [setn("a", -0.8123456)])

cases.case("curve", [
    "f(x) = x^2", "m = {{0, 1}, {1, 0}}", "L = ApplyMatrix(m, {f})",
    "c = Element(L, 1)", "p = Text(c)",
], [])

cases.write()
