"""The turtle: its commands, the playback of its path, what reads it, and what
undo, redo and a saved file keep of it.

The step `look` records the path (`turtle_commands`: what a drawing is told),
the heading in degrees, the pen and the progress of the playback.
"""

from caselib import Cases, setn
from scriptlib import click, look, run, script

cases = Cases("turtle")

STATE = ("turtle_commands", "turtle_completed", "turtle_progress", "turtle_angle",
         "turtle_pen", "turtle_speed")
PLAY = ("turtle_completed", "turtle_progress", "animating")


def frames(n, fps=None):
    step = {"action": "animate", "frames": n}
    if fps is not None:
        step["fps"] = fps
    return step


def state(label="T"):
    return look(label, *STATE)


def play(label="T"):
    return look(label, *PLAY)


UNDO, REDO = {"action": "undo"}, {"action": "redo"}
RELOAD, FILE = {"action": "reload"}, {"action": "reload_ggb"}
TRIP = ["TurtleForward(T, 3)", "TurtleLeft(T, pi / 2)", "TurtleForward(T, 2)",
        "TurtleRight(T, 30°)", "TurtleBack(T, 1)", "TurtleUp(T)", "TurtleForward(T, 4)",
        "TurtleDown(T)"]

# == each command

cases.topic("commands")

cases.case("commands", ["T = Turtle()"], [
    state(),
    look("T", "color", "alpha", "visible", "label_shown", "thickness", "fill_type", "animating"),
] + [step for line in TRIP for step in (run(line), state())])

# One command at a time from the start.
for line in ("TurtleForward(T, 2.5)", "TurtleForward(T, -2)", "TurtleBack(T, 2)",
             "TurtleLeft(T, 1)", "TurtleLeft(T, -1)", "TurtleRight(T, 45°)", "TurtleUp(T)",
             "TurtleDown(T)", "TurtleForward(T, 0)", "TurtleLeft(T, 0)", "SetCoords(T, 2, 3)",
             "SetCoords(T, 2, 3, 4)"):
    cases.case("single", ["T = Turtle()"], [run(line), state()])

# The label of a new turtle.
cases.case("label", ["A = (1, 1)"], [
    run("Turtle()"), run("Turtle()"), run("Turtle[]"), run("turtle1 = Turtle()"),
    run("TurtleForward(turtle1, 1)"), run("TurtleForward(turtle2, 2)"),
    state("turtle1"), state("turtle2"), run("Rename(turtle2, \"Z\")"), run("TurtleForward(Z, 1)"),
    state("Z"), run("Delete(turtle1)"), run("TurtleForward(turtle1, 1)"), run("Turtle()"),
])

# == errors

cases.case("errors", ["T = Turtle()", "A = (1, 2)", "a = 2", "x1 = \"two\""], [
    run("Turtle(1)"), run("Turtle(A)"), run("u = Turtle(1, 2)"),
    run("TurtleForward()"), run("TurtleForward(T)"), run("TurtleForward(T, 1, 2)"),
    run("TurtleForward(A, 1)"), run("TurtleForward(T, A)"), run("TurtleForward(T, x1)"),
    run("TurtleForward(A)"), run("TurtleForward(q, 1)"), run("TurtleForward(T, q)"),
    run("TurtleBack(T)"), run("TurtleBack(T, A)"), run("TurtleLeft(T)"), run("TurtleLeft(a, 1)"),
    run("TurtleRight(T, A)"), run("TurtleRight()"), run("TurtleUp()"), run("TurtleUp(A)"),
    run("TurtleDown()"), run("TurtleDown(a)"), run("TurtleUp(T, 1)"), run("TurtleDown(T, A, 2)"),
    run("SetTurtleSpeed(T, 2)"), run("TurtleForward(Turtle(), 1)"),
    run("TurtleForward(T, Length(x1))"), run("TurtleForward(T, T)"), run("TurtleLeft(T, x(T))"),
    state(),
])

# Undefined and infinite numbers.
for line in ("TurtleForward(T, ?)", "TurtleForward(T, infinity)", "TurtleBack(T, 1 / 0)",
             "TurtleLeft(T, ?)", "TurtleRight(T, infinity)", "SetCoords(T, ?, 1)",
             "TurtleForward(T, 1E300)", "TurtleLeft(T, 1E20)"):
    cases.case("nonfinite", ["T = Turtle()"], [
        run(line), state(), frames(2), play(),
        run("TurtleForward(T, 1)"), state(), frames(40), play()])

# == what reads a turtle: it is a point

cases.case("reads", [
    "T = Turtle()", "A = (4, 3)", "d = Distance(T, A)", "s = Segment(T, A)", "M = Midpoint(T, A)",
    "a = x(T)", "b = y(T)", "B = T + (1, 1)", "C = T", "txt = \"at \" + T",
    "v = Vector(T)", "L = {T, A}", "k = Circle(T, 2)", "R = Rotate(T, 90°)",
], [
    run("TurtleForward(T, 3)"), run("TurtleLeft(T, pi / 2)"), run("TurtleForward(T, 2)"),
    run("SetCoords(T, 1, 1)"), run("TurtleForward(T, 1)"), run("SetValue(A, T)"),
    run("n = Name(T)"), run("e = IsDefined(T)"), run("SetValue(T, (5, 5))"),
    state(),
])

cases.case("redefine", ["A = (1, 1)", "T = Turtle()"], [
    run("TurtleForward(T, 2)"), run("SetValue(T, A)"), state(), run("T = (2, 2)"),
    run("TurtleForward(T, 2)"), run("A = Turtle()"), run("TurtleForward(A, 2)"), state("A"),
])

# == playback

cases.case("playback", ["T = Turtle()", "a = x(T)"], [
    run("TurtleForward(T, 3)"), run("TurtleLeft(T, pi / 2)"), run("TurtleForward(T, 2)"),
    play(), frames(1), play(), frames(29), play(), frames(60), play(), frames(15), play(),
    frames(30), play(), frames(60), play(), frames(5), play(),
    run("TurtleForward(T, 1)"), play(), frames(15), play(), frames(30), play(),
])

cases.case("playback", ["T = Turtle()"], [
    run("TurtleForward(T, 3)"), run("TurtleUp(T)"), run("TurtleRight(T, pi)"), run("TurtleDown(T)"),
    run("TurtleBack(T, 2)"),
    frames(1, 6), play(), frames(17, 6), play(), frames(6, 6), play(), frames(30, 6), play(),
])

# StartAnimation and the buttons of a turtle.
cases.case("start", ["T = Turtle()", "a = Slider(0, 10)"], [
    run("TurtleForward(T, 2)"), play(),
    run("StartAnimation(T, false)"), play(), frames(15), play(),
    run("StartAnimation(T)"), play(), frames(15), play(),
    run("StartAnimation(T, true)"), play(), frames(15), play(),
    run("StartAnimation(a, T)"), play(), frames(15), play(),
    run("StartAnimation(a, T, false)"), play(), frames(15), play(),
    run("StartAnimation()"), frames(15), play(),
    run("StartAnimation(false)"), frames(15), play(),
    run("StartAnimation(T, a, T)"),
    {"action": "animation", "label": "T", "playing": True}, frames(15), play(),
    {"action": "animation", "label": "T", "playing": False}, frames(15), play(),
])

# Two turtles and a slider take their steps together.
cases.case("two", ["T = Turtle()", "U = Turtle()", "a = Slider(0, 10)", "d = Distance(T, U)"], [
    run("TurtleForward(T, 1)"), run("TurtleLeft(U, 90°)"), run("TurtleForward(U, 2)"),
    run("StartAnimation(a)"), frames(20), play("T"), play("U"), frames(60), play("T"), play("U"),
])

# == scripts

cases.case("scripts", ["T = Turtle()", "a = 1", "A = (0, 0)", "n = 0"], [
    script("A", "click", "Repeat(4, TurtleForward(T, a), TurtleLeft(T, 90°))\nSetValue(a, a + 1)"),
    script("T", "update", "SetValue(n, n + 1)"),
    click("A"), state(), click("A"), state(),
    run("Execute(Sequence(\"TurtleForward(T, \" + k + \")\", k, 1, 3))"), state(),
    script("T", "click", "TurtleRight(T, 1)"), click("T"), state(),
    setn("a", 5), click("A"), state(),
    frames(3), play(),
])

# == undo, redo and files

cases.case("undo", ["T = Turtle()", "a = x(T)"], [
    run("TurtleForward(T, 3)"), run("TurtleLeft(T, pi / 2)"), run("TurtleForward(T, 2)"), state(),
    UNDO, state(), UNDO, state(), REDO, state(), REDO, state(),
    run("TurtleForward(T, 1)"), state(), UNDO, state(),
])

cases.case("undo", ["T = Turtle()"], [
    run("TurtleForward(T, 2)"), run("TurtleUp(T)"), frames(20), play(),
    run("TurtleForward(T, 1)"), UNDO, state(), play(), frames(20), play(),
])

cases.case("undo", ["A = (1, 1)"], [
    run("T = Turtle()"), run("TurtleForward(T, 2)"), run("Delete(T)"), UNDO, state(), UNDO, UNDO, REDO,
    state(), REDO, state(),
])

# Undo of another object's change.
cases.case("undo", ["T = Turtle()", "a = 1"], [
    run("TurtleForward(T, 2)"), run("TurtleLeft(T, pi / 2)"), setn("a", 2), state(), UNDO, state(),
    run("TurtleForward(T, 1)"), state(),
])

for step in (RELOAD, FILE):
    cases.case("reload", ["T = Turtle()", "a = x(T)", "A = (4, 4)", "s = Segment(T, A)"],
               [run(line) for line in TRIP] + [
        state(), look("T", "animating"), step, state(), look("T", "animating", "color"),
        run("TurtleForward(T, 1)"), state(), frames(20), play(), step, state(),
    ])

# A turtle that was never moved, and one whose animation is off.
for step in (RELOAD, FILE):
    cases.case("reload", ["T = Turtle()", "U = Turtle()"], [
        run("TurtleForward(U, 1)"), run("StartAnimation(U, false)"), frames(4), play("U"), step,
        state("T"), state("U"), look("T", "animating"), look("U", "animating"), frames(4),
        play("T"), play("U"),
    ])

# The scripts and the style of a turtle are saved.
cases.case("reload", ["T = Turtle()", "n = 0"], [
    script("T", "update", "SetValue(n, n + 1)"),
    run("SetColor(T, \"Red\")"), run("SetCaption(T, \"tortoise\")"), run("ShowLabel(T, true)"),
    run("SetLayer(T, 3)"), run("SetVisibleInView(T, 1, false)"),
    look("T", "color", "caption", "label_shown", "layer", "in_view"),
    FILE, look("T", "color", "caption", "label_shown", "layer", "in_view"),
    run("TurtleForward(T, 1)"), state(),
])

# == what makes the drawing of a turtle anew

cases.case("drawing", ["T = Turtle()", "n = 0"], [
    run("TurtleForward(T, 2)"), run("TurtleLeft(T, pi / 2)"),
    run("SetVisibleInView(T, 1, true)"), state(),
    run("SetVisibleInView(T, 1, false)"), state(),
    run("TurtleForward(T, 1)"), state(), frames(40), play(),
    run("SetVisibleInView(T, 1, true)"), state(),
    run("TurtleForward(T, 1)"), state(),
])

# A hidden turtle read again has no drawing: it starts from the origin.
for step in (UNDO, RELOAD, FILE):
    cases.case("drawing", ["T = Turtle()", "a = x(T)", "b = 1"], [
        run("TurtleForward(T, 2)"), run("SetVisibleInView(T, 1, false)"), setn("b", 2), step,
        state(), run("TurtleLeft(T, pi / 2)"), run("TurtleForward(T, 1)"), state(),
        run("SetVisibleInView(T, 1, true)"), state(), step if step != UNDO else RELOAD, state(),
    ])

cases.case("drawing", ["T = Turtle()"], [
    run("TurtleForward(T, 2)"), run("SetConditionToShowObject(T, false)"), state(), FILE, state(),
    run("TurtleForward(T, 1)"), state(),
])

cases.case("drawing", ["T = Turtle()"], [
    run("TurtleForward(T, 2)"), run("SetLayer(T, 2)"), run("ShowLabel(T, true)"),
    run("SetPointSize(T, 7)"), run("SetLineThickness(T, 9)"), run("SetColor(T, \"Blue\")"),
    run("SetFilling(T, 0.5)"), run("ZoomIn(2)"), run("ShowAxes(false)"), state(),
    look("T", "color", "alpha", "thickness", "point_size", "fill_type", "label_shown"),
    FILE, look("T", "color", "alpha", "thickness", "point_size", "fill_type", "label_shown"),
])

# Changes of other objects keep the path.
cases.case("others", ["T = Turtle()", "a = 1", "b = a + 1", "A = (1, 1)", "c = 2"], [
    run("TurtleForward(T, 2)"), run("TurtleLeft(T, pi / 2)"),
    run("Delete(A)"), run("TurtleForward(T, 1)"), state(),
    run("c = 5"), run("TurtleForward(T, 1)"), state(),
    run("b = 2 a + 1"), state(), run("TurtleForward(T, 1)"), state(),
    run("a = 3"), state(), run("TurtleForward(T, 1)"), state(),
    {"action": "redefine", "line": "a = c"}, state(), run("TurtleForward(T, 1)"), state(),
    run("Rename(c, \"d\")"), run("UpdateConstruction()"), run("TurtleForward(T, 1)"), state(),
])

cases.case("again", ["T = Turtle()", "a = 1"], [
    run("TurtleForward(T, 2)"), run("TurtleLeft(T, pi / 2)"), run("T = Turtle()"), state(),
    run("TurtleForward(T, 2)"), state(),
])

cases.case("again", ["T = Turtle()", "a = x(T)"], [
    run("TurtleForward(T, 2)"), run("T = Turtle()"), run("TurtleForward(T, 2)"), state(),
])

# What an undefined turtle is after a reload.
for line in ("TurtleForward(T, ?)", "TurtleForward(T, infinity)", "TurtleLeft(T, ?)"):
    cases.case("lost", ["T = Turtle()", "a = x(T)"], [
        run(line), FILE, state(), run("TurtleForward(T, 1)"), state(), run("SetCoords(T, 1, 2)"), state(),
        RELOAD, state(),
    ])

# The number of updates a command makes.
cases.case("updates", ["T = Turtle()", "n = 0", "a = x(T)", "m = 0"], [
    script("T", "update", "SetValue(n, n + 1)"), script("a", "update", "SetValue(m, m + 1)"),
    run("SetCoords(T, 2, 3)"), run("TurtleForward(T, 1)"), run("TurtleUp(T)"), run("TurtleLeft(T, 1)"),
    run("SetVisibleInView(T, 1, false)"), run("SetVisibleInView(T, 1, true)"),
    run("UpdateConstruction()"), run("StartAnimation(T, false)"), run("StartAnimation(T, true)"),
    frames(1), frames(60), frames(1),
])

cases.case("copies", ["T = Turtle()", "A = (1, 1)"], [
    run("TurtleForward(T, 2)"), run("C = T"), run("CopyFreeObject(T)"), run("P = CopyFreeObject(T)"),
    run("TurtleForward(C, 1)"), run("TurtleForward(T, 1)"),
])

cases.write()
