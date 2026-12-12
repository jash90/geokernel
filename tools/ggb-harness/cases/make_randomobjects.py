"""Random commands of a function, a point and a list whose values do not
depend on the numbers drawn: bounds that leave one value, the sign of a
leading coefficient of -1, regions of one point, sorted shuffles and
samples, and undefined inputs. The numbers drawn are checked against the
reference generator by unit tests and the t-pairs.
"""

from caselib import Cases, setn

cases = Cases("randomobjects")

# `RandomPolynomial`: equal bounds leave one polynomial; a leading
# coefficient of -1 prints as a sign (`MinusOne`).
cases.case("polynomial", [
    "n = 2",
    "f = RandomPolynomial(n, 3, 3)",
    "g = RandomPolynomial(n, -1, -1)",
    "h = RandomPolynomial(2, 0, 0)",
    "k = RandomPolynomial(1, 0.2, 0.8)",
    "m = RandomPolynomial(-1, 1, 2)",
    "p = RandomPolynomial(n, 2.5, 3.5)",
], [setn("n", 3), setn("n", 0), setn("n", -1)])

# `RandomPointIn`: a box of no size, a polygon and a list of one point.
cases.case("pointin", [
    "n = 2",
    "A = RandomPointIn(n, n, 1, 1)",
    "B = RandomPointIn(1, 1, n, n)",
    "C = RandomPointIn(1, 1, 0/0, 2)",
    "P = Polygon((n, 1), (n, 1), (n, 1))",
    "D = RandomPointIn(P)",
    "l = {(3, n)}",
    "E = RandomPointIn(l)",
    "F = RandomPointIn((n, 3), (n, 3), (n, 3))",
    "G_1 = (4, n)",
    "G = RandomPointIn(G_1, G_1, G_1, G_1)",
    "c = Circle((n, 1), 0)",
    "H = RandomPointIn(c)",
    "k: x^2 - y^2 = n",
    "K = RandomPointIn(k)",
], [setn("n", 5), setn("n", -1)])

# `RandomNormal` of no deviation, `RandomBinomial` with a probability of
# 0 or 1, and undefined inputs.
cases.case("distributions", [
    "n = 4",
    "a = RandomNormal(n, 0)",
    "b = RandomNormal(1, -1)",
    "c = RandomBinomial(n, 1)",
    "d = RandomBinomial(n, 0)",
    "e = RandomBinomial(5, -1)",
    "p = RandomPoisson(0)",
    "q = RandomPoisson(n) >= 0",
    "r = RandomBinomial(n, 0.5) <= n",
], [setn("n", 7), setn("n", -2)])

# `Shuffle` and `Sample`: sorted, of one element, too long or empty.
cases.case("lists", [
    "n = 3",
    "l = Sort(Shuffle({3, 1, 2}))",
    "m = Shuffle({n})",
    "k = Length(Shuffle(1..n))",
    "e = Shuffle({})",
    "s = Sample({n}, 3, true)",
    "t = Sample({1, 2}, 3)",
    "u = Sort(Sample({3, 1, 2}, 3))",
    "v = Sample({1}, 0)",
    "w = Length(Sample({1, 2, 3, 4}, n))",
    "o = Sort(Shuffle(3, 1, n))",
    "q = Shuffle((n, 1), (n, 1))",
], [setn("n", 4), setn("n", 1)])

cases.write()
