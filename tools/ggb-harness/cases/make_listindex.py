"""GGBScript: `SetValue(list, index)`, which selects an element of a list.

The step `look` records the selected index (`getSelectedIndex`, from 0).
"""

from caselib import Cases, setn
from scriptlib import click, look, run, script

UNDO = {"action": "undo"}
REDO = {"action": "redo"}
RELOAD = {"action": "reload"}

OBJECTS = [
    "A = (1, 2)",
    "n = 3",
    "c = 0",
    "L = {5, 6, 7, 8}",
    "D = Sequence(k^2, k, 1, n)",
    "M = {{1, 2}, {3, 4}}",
    "E = {}",
    "b = true",
    "w = 45°",
]

cases = Cases("listindex")


def seen(label):
    return look(label, "selected_index")


cases.case("select", OBJECTS, [
    seen("L"),
    script("A", "click", "SetValue(L, 3)"),
    click("A"),
    seen("L"),
    run("SetValue(L, n - 1)"),
    seen("L"),
    UNDO,
    seen("L"),
    REDO,
    seen("L"),
    RELOAD,
    seen("L"),
    run("SetValue(L, 1)"),
    seen("L"),
    RELOAD,
    seen("L"),
])

# == rounding and the bounds of the list
cases.case("bounds", OBJECTS, [
    step for value in ["2.5", "2.49", "3.5", "4", "5", "4.4999", "0", "2", "-1", "-0.6", "0.4",
                       "10^20", "2", "-10^20", "w", "Infinity"]
    for step in (run(f"SetValue(L, {value})"), seen("L"))
])

# == lists that are not free, matrices, the empty list
cases.case("kinds", OBJECTS, [
    run("SetValue(D, 2)"),
    seen("D"),
    run("SetValue(D, 3)"),
    seen("D"),
    setn("n", 2),
    seen("D"),
    run("SetValue(M, 2)"),
    seen("M"),
    run("SetValue(E, 2)"),
    seen("E"),
    run("SetValue(L, b)"),
    seen("L"),
])

# == the selection stays with the list while its elements change
cases.case("elements", OBJECTS, [
    run("SetValue(L, 4)"),
    seen("L"),
    run("SetValue(L, 2, 60)"),
    seen("L"),
    run("SetValue(L, {1, 2})"),
    seen("L"),
    run("SetValue(L, {1, 2, 3, 4, 5})"),
    seen("L"),
    run("SetValue(L, 5)"),
    seen("L"),
    run("SetValue(L, 6, 3)"),
    seen("L"),
])

# == the update event
cases.case("event", OBJECTS, [
    script("L", "update", "SetValue(c, c + 1)"),
    run("SetValue(L, 2)"),
    run("SetValue(L, 2)"),
    run("SetValue(L, 9)"),
    run("SetValue(L, 1)"),
])

cases.write()
