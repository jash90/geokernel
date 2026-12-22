"""Juxtaposed object labels and whole-label precedence."""

from caselib import Cases, setn

cases = Cases("compactlabels")
cases.case("products", [
    "uv = 2",
    "mn = 3",
    "p = uvmn + 0 uv",
    "q = mnuv + 0 mn",
    "values = {uvmn, 2uvmn, uv}",
    "f(x) = uvmnx + 0 uv",
], [setn("uv", 5), setn("mn", -1)])
cases.case("precedence", [
    "ab = 2",
    "cd = 3",
    "abcd = 7",
    "p = abcd",
    "a = 5",
    "bce = 11",
    "ce = 13",
    "q = abce + 0 a",
], [setn("bce", 17), setn("ab", 19)])
cases.case("indexed", [
    "aa_1 = 2",
    "bb_{23} = 3",
    "aa = 7",
    "bb = 11",
    "p = aa_1bb_{23} + 0 aa",
    "q = aa2bb + 0 aa",
], [setn("aa_1", 5), setn("bb_{23}", -1)])
cases.write()
