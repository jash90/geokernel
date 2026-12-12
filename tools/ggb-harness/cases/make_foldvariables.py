"""`Sum` and `Product` of an expression with a free variable other than
`x`: the result is a function of that variable (`AlgoFoldExpression`).
"""

from caselib import Cases, setn

cases = Cases("foldvariables")

cases.case("free", [
    "n = 3",
    "g = Sum(t^k, k, 1, n)",
    "a = g(2)",
], [setn("n", 4), setn("n", 0)])

cases.case("product", [
    "m = 2",
    "h = Product(t + k, k, 1, m)",
    "b = h(-3)",
], [setn("m", 3), setn("m", 1)])

cases.write()
