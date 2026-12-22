"""Value text of copied functions and typed equations."""

from caselib import Cases, setn

cases = Cases("valueforms")
cases.case("sequence", [
    "a = 3",
    "d = 5",
    "w = π / d",
    "L = Sequence(sin(k * π * a) / k^2 * sin(k * π * x / a), k, 1, 2)",
    "M = Sequence(cos(k * w / 3 * x), k, 1, 2)",
    "T = Text(L)",
    "U = Text(M)",
], [setn("d", -5)])
cases.case("nestedsequence", [
    "a = 3",
    "L = Sequence({k * x, cos(k * a) * x}, k, 1, 2)",
    "T = Text(L)",
], [setn("a", 4)])
cases.case("restrictedlist", [
    "a = 4",
    "upper = 2a",
    "L = {Function(a^2 - x^2, 0, a), Function(a^2 + x^2, a, upper)}",
    "T = Text(L)",
], [setn("a", 3)])
cases.case("conic", [
    "a = 2",
    "p: (x - a)^2 - 3 * a * (y - 1) = 0",
    "r: (y - a)^2 - 3 * a * (x - 1) = 0",
    "q = If(a > 0, p, r)",
    'T = "" + q',
], [setn("a", -4)])
cases.case("emptysum", [
    "n = 2",
    "L = Sequence(k * x, k, 1, n)",
    "f(x) = 2 Sum(L, n)",
], [setn("n", 0), setn("n", 1)])
cases.case("locusoverflow", [
    "s = Slider(0, 1)",
    "A = (3, 4)",
    "B = (0, 0)",
    "Q = Dilate(A, If(s < 0.5, 1, 10^308), B)",
    "L = Locus(Q, s)",
], [])
cases.write()
