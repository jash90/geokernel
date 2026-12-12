"""`ParseToFunction(text, list)`: a function of the variables the texts of
the list name, or of `x` and `y` for an empty list, that follows its text
and the objects the text names.
"""

from caselib import Cases, setn

cases = Cases("parsefunctions")

cases.case("variables", [
    "n = 2",
    "t = \"u v + \" + n",
    "g = ParseToFunction(t, {\"u\", \"v\"})",
    "f = ParseToFunction(\"x n + y\", {})",
    "h = ParseToFunction(\"x+\", {})",
    "b = g(3, n)",
], [setn("n", 5), setn("n", -1)])

cases.write()
