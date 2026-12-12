"""TableText reads named cells' foreground and background colors."""

from caselib import Cases, mv
from scriptlib import run


cases = Cases("tablecellstyle")
cases.case("colors", [
    's = "hello world"',
    "A = (1, 2)",
    "row = {s, A}",
    "cells = {row, {1, 2}}",
    "table = TableText(cells)",
], [run('SetColor(A, "#1266AD")'), run('SetBackgroundColor(s, "#FEDE80")'),
    run('SetColor(s, "#202040")'), mv("A", 3, 4), run('SetColor(A, "black")')])
cases.write()
