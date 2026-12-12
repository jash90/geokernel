"""List-valued expressions in four-argument folds."""

from caselib import Cases, setn

cases = Cases("listfold")
cases.case("elements", [
    "n = 3",
    "p = Product({k, 2k}, k, 1, n)",
    "v = Element(p, 2)",
], [setn("n", 1), setn("n", 4), setn("n", 0)])
cases.case("matrix", [
    "p = Product({{k, 1}, {0, 1}}, k, 1, 3)",
], [])
cases.case("range", [
    "p = Product({k, k^2}, k, -0.5, 2.5)",
], [])
cases.case("lengths", [
    "p = Product(Sequence(k), k, 1, 3)",
], [])
cases.case("broadcast", [
    "p = Product(If(k == 1, {{2}, 3}, {4, {5}}), k, 1, 2)",
], [])
cases.case("list", [
    "p = Product({{1, 2, 3}, {100, 1, 2}})",
    "q = Product(Sequence({{k, 1}, {0, 1}}, k, 1, 3))",
    "r = Product(Sequence({{k, 1}, {0, 1}}, k, 1, 3), 3)",
], [])
cases.write()
