"""Kernel parity 8: rank statistics as the reference computes them, text
commands, and iterations of lists, texts and circles.
"""

import random

from caselib import Cases, setn

cases = Cases("kernelparityeight")


def ggb_list(values):
    return "{" + ", ".join(values) + "}"


# == percentileorder
# The raw form evaluates commons-math's legacy `Percentile` on the data
# itself: undefined samples stay in the work array and the quickselect with
# median-of-3 pivots decides where they land.
down = ["0/0"] + [str(k) for k in range(15, 0, -1)]
up = [str(k) for k in range(1, 16)] + ["0/0"]
cases.case("percentileorder", [
    f"a = Percentile({ggb_list(down)}, 0.8)",
    f"b = Percentile({ggb_list(up)}, 0.8)",
    "p = 0.3",
    f"c = Percentile({ggb_list(down)}, p)",
    f"d = Percentile({ggb_list(up)}, p)",
], [setn("p", 0.05), setn("p", 0.5), setn("p", 0.95), setn("p", 1)])

rng = random.Random("kernelparityeight-percentileorder")
for size in (17, 23, 31, 40, 64):
    values = [str(rng.randint(-9, 9)) for _ in range(size)]
    for _ in range(3):
        values[rng.randrange(size)] = "0/0"
    cases.case("percentileorder", [
        f"l = {ggb_list(values)}",
        "p = 0.25",
        "a = Percentile(l, p)",
        "b = Percentile(l, 0.5)",
        "c = Percentile(l, 0.9)",
    ], [setn("p", 0.01), setn("p", 0.37), setn("p", 0.75), setn("p", 0.99)])

# == percentilefrequencies
# `AlgoMedian.convertValueFreqListToArrays`: `(int)` casts that saturate,
# repeated values and the total added in wrapping 32-bit arithmetic.
cases.case("percentilefrequencies", [
    "p = 0.5",
    "a = Percentile({1, 10}, {1, 2147483647}, p)",
    "b = Percentile({1, 10}, {2147483647, 1}, p)",
    "c = Percentile({1, 10}, {2147483648, 0}, p)",
    "d = Percentile({1, 1, 10}, {2147483647, 1, 0}, p)",
    "e = Percentile({1, 10}, {2147483647, 2147483647}, p)",
    "f = Percentile({3, 1, 3, 2}, {1, 2, 3, 0.5}, p)",
], [setn("p", 0.1), setn("p", 0.9), setn("p", 1)])

# == rankcounts
cases.case("rankcounts", [
    "m = 2147483643",
    "a = Q1({1, 10}, {m, 1})",
    "b = Q3({1, 10}, {m, 1})",
    "c = Median({1, 10}, {m, m})",
    "d = Median({1, 10, 20}, {m, 1, 1})",
    "e = Q3({1, 2, 3}, {1, m, 1})",
    "f = Q1({4, 4, 5}, {m, 4, 1})",
], [setn("m", 2147483644), setn("m", 2147483645), setn("m", 2147483646), setn("m", 2147483647), setn("m", 1e10), setn("m", 715827883)])

# == rankkept
# `AlgoQ1` and `AlgoQ3` skip lists of different lengths and a grouped
# `AlgoMedian` with no class that reaches half the total leaves its output.
cases.case("rankkept", [
    "m = 4",
    "f = Sequence(1, k, 1, m)",
    "a = Q1({1, 2, 3, 4}, f)",
    "b = Q3({1, 2, 3, 4}, f)",
    "u = 1",
    "v = 1",
    "c = Median({0, 1, 2}, {u, v})",
    "d = Q1({1, 2, 3}, {1, 1})",
    "e = Median({0, 1, 2}, {0.5, 0.5})",
], [setn("m", 2), setn("m", 3), setn("m", 4), setn("u", 0.5), setn("v", 0.5), setn("u", 3), setn("v", 0.2), {"action": "reload"}])

# == statsangles
# `AlgoStats1D` makes an unbounded angle when its list starts with an angle.
cases.case("statsangles", [
    "a = 30°",
    "l = {a, 60°}",
    "t1 = Text(Sum(l))",
    "t2 = Text(Product(l))",
    "t3 = Text(Mean(l))",
    "t4 = Text(SD(l))",
    "t5 = Text(Variance(l))",
    "t6 = Text(SampleSD(l))",
    "t7 = Text(SampleVariance(l))",
    "t8 = Text(MAD(l))",
    "t9 = Text(Mean(l, {1, 2}))",
    "t10 = Text(Sum(l, 1))",
    "t11 = Text(Mean({1, 30°}))",
    "t12 = Text(Sum({200°, 300°}))",
    "t13 = Text(Product(l, {1, 2}))",
    "t14 = Text(Mean({30°, 1}))",
    "t15 = Text(SigmaXX(l, {1, 2}))",
    "t16 = Text(Median(l))",
    "t17 = Text(Sum(l, {2, 1}))",
    "t18 = Text(Sxx(l))",
    "t19 = Text(SigmaXX(l))",
    "L = {Mean(l), Sum(l), Median(l), SD(l)}",
], [{"action": "set_number", "label": "a", "value": 3.0}, {"action": "reload"}])

# == statswrap
# Separate complex numbers wrap into a list of points; an empty list at
# creation fails the one-list moments (`GeoList.get(0)`).
cases.case("statswrap", [
    "a = Mean(1 + ί, 2 + 3ί)",
    "b = SD(1 + ί, 2 + 3ί, 4 + 0ί)",
    "c = SigmaXX(1 + ί, 2 + 3ί)",
    "d = Sxx(1 + ί, 2 + 3ί)",
], [
    {"action": "reject", "line": "e = Sxx({})"},
    {"action": "reject", "line": "f = SigmaXX({})"},
    {"action": "reject", "line": "g = Mean(30°, 60°)"},
    {"action": "reject", "line": "h = SD(1 + ί, 2 + 3ί, 4)"},
])
cases.case("statswrap", [
    "L = {{(1, 2), (3, 5)}, {(2, 2), (4, 1), (0, 0)}}",
    "a = Zip(Sxx(p), p, L)",
    "b = Zip(SigmaXX(p), p, L)",
    "M = {{1, 2}, {3, 4, 5}}",
    "c = Zip(Sxx(p), p, M)",
    "d = Sequence(SigmaXX(M(k)), k, 1, 2)",
    "e = SigmaXX({}, {})",
], [])

# == iterationlocals
# Local variables of any class: lists, texts, circles and conics.
cases.case("iterationlocals", [
    "n = 3",
    "L = IterationList(Append(a, Length(a)), a, {{1}}, n)",
    "M = Iteration(Join(a, b), a, b, {{1}, {2, 3}}, n)",
    "T = IterationList(a + \"x\", a, {\"b\"}, n)",
    "U = Iteration(b + a, a, b, {\"p\", \"q\"}, n)",
    "V = IterationList(Reverse(a), a, {{1, 2, 3}}, n)",
], [setn("n", 1), setn("n", 0), setn("n", 5), setn("n", -1), setn("n", 2)])
cases.case("iterationlocals", [
    "n = 3",
    "A = (1, 1)",
    "c = Circle(A, 1)",
    "C = IterationList(Dilate(a, 2, A), a, {c}, n)",
    "D = {Iteration(Translate(a, Vector((1, 0))), a, {c}, n)}",
    "E = IterationList(Circle(Center(a), Radius(a) + 1), a, {c}, n)",
    "e = Ellipse((0, 0), (2, 0), 3)",
    "F = IterationList(Rotate(a, 30°), a, {e}, n)",
    "G = {Iteration(Dilate(a, 0.5), a, {e}, n)}",
], [setn("n", 1), setn("n", 4), {"action": "move", "label": "A", "x": -1.0, "y": 2.0}, setn("n", 0)])

cases.case("iterationlocals", [
    "n = 3",
    "g = Line((0, 0), (1, 1))",
    "s = Segment((0, 0), (2, 0))",
    "v = Vector((1, 2))",
    "L = IterationList(Rotate(a, 45°), a, {g}, n)",
    "S = IterationList(Dilate(a, 2), a, {s}, n)",
    "V = IterationList(Rotate(a, 90°), a, {v}, n)",
], [setn("n", 1), setn("n", 4), setn("n", 0)])

cases.write()
