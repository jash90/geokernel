"""Scalar distribution helpers in a function and a sequence."""

from caselib import Cases, setn

cases = Cases("functiondistribution")
cases.case("normal", [
    "s = 2", "a = 1",
    "f(x) = x + Normal(0, s, a)",
    "v = f(2)",
], [setn("s", -1), setn("a", 2), setn("s", 1)])
cases.case("sequence", [
    "s = 2", "a = 1",
    "L = Sequence(k + Normal(0, s, a), k, 1, 3)",
], [setn("s", -4), setn("a", 2), setn("s", -3), setn("s", -2), setn("s", 1)])
cases.write()
