"""Full-precision samples for combinatorics and scalar curvature."""

from caselib import Cases, mv, setn

cases = Cases("kernelmathprecision")
cases.case("binomial", [
    "n = 2^60",
    "c = nCr(n, 2)",
], [
    setn("n", 2**54 + 8),
    setn("n", 2**56),
    setn("n", 2**62),
    setn("n", 2**53 + 2),
])
cases.case("permutations", [
    "n = 2^55",
    "p = nPr(n, 6)",
    "q = nPr(n, 3)",
], [
    setn("n", 2**54 + 8),
    setn("n", 2**56),
    setn("n", 2**60),
    setn("n", 2**63),
    setn("n", 2**64),
])
cases.case("function", [
    "f(x) = x^3 - 2x",
    "P = (0.75, 4)",
    "k = Curvature(P, f)",
], [mv("P", -0.5, 2), mv("P", 1.25, 0)])
cases.case("conic", [
    "c: 4x^2 + 9y^2 = 36",
    "P = (3, 0)",
    "k = Curvature(P, c)",
], [mv("P", 0, 2), mv("P", 4, 3)])
cases.write()
