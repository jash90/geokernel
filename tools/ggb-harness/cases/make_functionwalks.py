"""`Sequence` and `Zip` of an expression that makes a function by a
command: every element is a copy of the function for one value of the
variable (`AlgoSequence`, `AlgoZip`).
"""

from caselib import Cases, setn

cases = Cases("functionwalks")

cases.case("commands", [
    "n = 3",
    "l = Sequence(Derivative(x^k), k, 1, n)",
    "q = Zip(Integral(a x), a, {2, n})",
    "m = Sequence(Polynomial((0, k), (1, 2k)), k, 1, 2)",
    "e = Element(l, 2)",
    "v = e(2)",
    "s = Length(l)",
], [setn("n", 4), setn("n", 1)])

cases.write()
