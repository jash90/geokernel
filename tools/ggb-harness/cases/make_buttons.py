"""Buttons made by a construction line: their caption, their place and their
click script, what undo and a saved file keep of them.
"""

from caselib import Cases, setn
from scriptlib import click, look, run, script

cases = Cases("buttons")

UNDO, REDO = {"action": "undo"}, {"action": "redo"}
FILE = {"action": "reload_ggb"}


def state(label="b"):
    return look(label, "caption", "visible", "label_shown")


cases.topic("lines")

for line in ("b = Button()", 'b = Button("Start")', 'b = Button("n is " + n)',
             "b = Button(t)"):
    cases.case("lines", ["n = 3", 't = "Text"', line],
               [state(), setn("n", 5), state(), run('SetCaption(b, "Other")'), state()])

# The script of a button changes the construction; undo takes it back.
cases.topic("click")
cases.case("click", ["n = 3", "A = (1, n)", 'b = Button("More")'], [
    script("b", "click", "SetValue(n, n + 1)\nSetCoords(b, 40, 50)"),
    click("b"), click("b"), UNDO, UNDO, REDO,
])
cases.case("click", ["T = Turtle()", 'b = Button("Walk")', "n = 1"], [
    script("b", "click", "TurtleForward(T, n)\nTurtleLeft(T, 90\u00b0)\nSetValue(n, n + 1)"),
    click("b"), click("b"), click("b"), look("T", "turtle_commands", "turtle_angle"), UNDO,
])
cases.case("click", ["check = true", 'b = Button("Hide")', "A = (1, 2)"], [
    script("b", "click", "SetVisibleInView(A, 1, check)\nSetValue(check, false)"),
    click("b"), look("A", "in_view"), click("b"), look("A", "in_view"),
])

# What a file keeps of a button and its script.
cases.topic("reload")
cases.case("reload", ["n = 3", 'b = Button("More")', "c = Button()"], [
    script("b", "click", "SetValue(n, n + 1)"), run("SetCoords(b, 120, 80)"), click("b"), FILE,
    state(), state("c"), click("b"),
])
cases.case("reload", ['b = Button("More")', "A = (1, 2)"], [
    run("Delete(b)"), UNDO, state(), run('Rename(b, "go")'), state("go"), FILE, state("go"),
])

cases.write()
