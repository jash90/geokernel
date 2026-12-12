"""Definedness of constant matrices before decomposition."""

from caselib import Cases, setn

cases = Cases("matrixdefined")
cases.case("constant", [
    "M = {{0/0, 0/0}, {0/0, 0/0}}",
    "n = IsDefined(M)",
    "s = SVD(M)",
    "P = {{0/0, 1}}",
    "m = IsDefined(P)",
], [])
cases.case("dependent", [
    "a = 1",
    "M = {{0/a}}",
    "n = IsDefined(M)",
], [setn("a", 0), setn("a", 1)])
cases.write()
