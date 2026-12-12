"""Optimizer cascades, iterated polygons and distributions of local values."""

from caselib import Cases, mv, setn

cases = Cases("sampledcommands")

cases.case("optimizers", [
    "u = Slider(0, 4)", "a = Slider(0, 6)", "b = Slider(0, 6)",
    "m = Minimize((a - u - 1)^2, a)", "q = Minimize((b - u / 2)^2, b)",
    "k = 2", "n = Minimize((m - q - k)^2, u)",
], [setn("k", 2.5), setn("u", 1)])

cases.case("distribution", [
    "s = -1",
    "l = Sequence(Normal(0, If(k < 2, 1, s), k), k, 1, 4)",
    "m = Sequence(Exponential(If(k < 2, 1, s), k), k, 1, 4)",
], [setn("s", 2), setn("s", -2)])

cases.case("polygon", [
    "A = (0, 0)", "B = (2, 0)", "C = (0, 2)", "q = Polygon(A, B, C)",
    "l = IterationList(Dilate(p, 2, A), p, {q}, 2)",
], [mv("B", 3, 1)])

cases.case("function", [
    "a = 1", "f(x) = a x^2",
    "l = IterationList(Dilate(g, 2, (0, 0)), g, {f}, 2)",
    "h = Iteration(Dilate(g, 2, (0, 0)), g, {f}, 2)",
    "s = h(4)",
], [setn("a", 3)])

cases.write()
