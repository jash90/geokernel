"""GGBScript: `UpdateConstruction` with random sliders, which take new values."""

from caselib import Cases
from scriptlib import look, run

UNDO = {"action": "undo"}
REDO = {"action": "redo"}

cases = Cases("randomslider")

cases.case("update", ["P = (1, 2)"], [
    run("a = Slider(0, 10, 1, 1, 100, false, true, false, true)"),
    run("b = Slider(-5, 5, 0.5, 1, 100, false, true, false, true)"),
    run("c = Slider(0, 10, 1, 1, 100, false, true, false, false)"),
    run("d = 2a + b"),
    look("a", "random"),
    run("SetSeed(5)"),
    run("UpdateConstruction()"),
    run("UpdateConstruction()"),
    run("UpdateConstruction(3)"),
    run("SetSeed(5)"),
    run("UpdateConstruction()"),
    run("UpdateConstruction(0)"),
    run("SetValue(a, 4)"),
    run("UpdateConstruction()"),
    UNDO,
    REDO,
])

# == an interval that changes
cases.case("interval", ["P = (1, 2)", "n = 4"], [
    run("a = Slider(0, n, 1, 1, 100, false, true, false, true)"),
    run("b = Slider(-2, n, 0.25, 1, 100, false, true, false, true)"),
    run("SetSeed(2)"),
    run("UpdateConstruction()"),
    run("UpdateConstruction()"),
    run("SetValue(n, 100)"),
    run("UpdateConstruction()"),
    run("UpdateConstruction()"),
])

cases.write()
