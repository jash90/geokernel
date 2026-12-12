"""Record TableText cells whose color comes from a dynamic expression."""

from caselib import Cases, mv, setn
from scriptlib import run


cases = Cases("tablecolor")
cases.case("dynamic", [
    "a = 0.25",
    "A = (0, 0)",
    's = "color"',
    "row = {s}",
    "cells = {row}",
    "table = TableText(cells)",
], [run("SetDynamicColor(s, a + x(A), 0, 1 - a)"), setn("a", 0.5),
    mv("A", 0.25, 1), run('SetColor(s, "black")')])
cases.write()
