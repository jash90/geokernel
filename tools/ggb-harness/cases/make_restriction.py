"""Restricted functions using the printed second argument as the variable."""

from caselib import Cases, setn

cases = Cases("restriction")
cases.case("numeric", [
    "f(x) = x^2",
    "g = Function(f, 2, 0, 3)",
    "m = g(2)",
    "n = g(4)",
    "s = Text(g)",
], [])
cases.case("expression", [
    "f(x) = x^2",
    "a = 1",
    "g = Function(f, a + 1, 0, 3)",
    "m = g(2)",
    "s = Text(g)",
], [setn("a", 9)])
cases.case("spelling", [
    "f(x) = x^2",
    "a = 1",
    "g = Function(f, (a+1), 0, 3)",
    "h = Function(f, 2.0, 0, 3)",
    "j = Function(f, a* (a + 2), 0, 3)",
    "s = Text(g)",
    "u = Text(h)",
    "v = Text(j)",
], [setn("a", 9)])
cases.write()
