"""A literal infinite slider bound is omitted on save."""

from caselib import Cases, setn

cases = Cases("shellsliderreload")
cases.case("infinite", ["B1 = Slider(0, 10)"], [
    {"action": "redefine", "line": "B1 = infinity"},
    setn("B1", 4),
    {"action": "reload_ggb"},
    {"action": "run", "line": "SetValue(B1, 7)"},
])
cases.case("argument", ["B1 = Slider(0, infinity)"], [
    {"action": "reload_ggb"},
    {"action": "run", "line": "SetValue(B1, 7)"},
])
cases.write()
