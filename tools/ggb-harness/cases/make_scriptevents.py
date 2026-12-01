"""GGBScript: the events besides a click: the end of a drag, and the updates
that animation frames and drags send.

`drag_end` sends the event of the end of a drag of the object; `animate` runs
the frames of the animation the scripts started.
"""

from caselib import Cases
from scriptlib import click, drag_end, run, script

cases = Cases("scriptevents")


def move(label, x, y):
    return {"action": "move", "label": label, "x": x, "y": y}


def animate(frames):
    return {"action": "animate", "frames": frames}


cases.case("drag", [
    "A = (1, 2)",
    "n = 0",
    "m = 0",
    "k = 2 n",
    "T = \"\"",
], [
    script("A", "dragEnd", "SetValue(n, n + 1)\nSetValue(T, \"%0 ended\")"),
    script("n", "update", "SetValue(m, m + 10)"),
    drag_end("A"),
    move("A", 3, 4),
    drag_end("A"),
    run("SetValue(n, 7)"),
    drag_end("n"),
    script("A", "update", "SetValue(m, m + 100)"),
    move("A", 2, 2),
    drag_end("A"),
    script("A", "dragEnd", ""),
    drag_end("A"),
])

cases.case("undo", [
    "A = (1, 2)",
    "n = 0",
], [
    script("A", "dragEnd", "SetValue(n, n + 1)\nB = A + (n, 0)"),
    drag_end("A"),
    {"action": "undo"},
    {"action": "redo"},
    drag_end("A"),
    {"action": "undo"},
    {"action": "undo"},
    {"action": "redo"},
    {"action": "reload"},
    drag_end("A"),
])

cases.case("failed", [
    "A = (1, 2)",
    "n = 0",
    "m = 0",
    "C = (5, 5)",
], [
    script("A", "dragEnd", "SetValue(q, 1)\nSetValue(n, n + 1)"),
    script("n", "update", "SetValue(m, m + 10)"),
    script("C", "click", "SetValue(n, 50)"),
    run("SetValue(n, 3)"),
    drag_end("A"),
    run("SetValue(n, 4)"),
    drag_end("A"),
    click("C"),
    run("RunUpdateScript(n)"),
    run("SetValue(n, 5)"),
    drag_end("A"),
])

cases.case("nested", [
    "A = (1, 2)",
    "n = 0",
    "m = 0",
], [
    script("A", "dragEnd", "RunUpdateScript(n)\nSetValue(n, 8)\nRunClickScript(A)"),
    script("A", "click", "SetValue(n, n + 1)\nSetCoords(A, n, n)"),
    script("n", "update", "SetValue(m, m + 10)"),
    drag_end("A"),
    drag_end("A"),
])

cases.case("frames", [
    "a = Slider(0, 5, 0.01, 1)",
    "b = 2 a",
    "n = 0",
    "m = 0",
], [
    script("a", "update", "SetValue(n, n + 1)"),
    script("b", "update", "SetValue(m, b + n)"),
    animate(4),
    run("StartAnimation(a)"),
    animate(1),
    animate(12),
    script("a", "update", ""),
    animate(3),
    run("StartAnimation(a, false)"),
    animate(3),
])

cases.case("order", [
    "a = Slider(0, 5, 0.01, 1)",
    "b = Slider(0, 5, 0.1, 2)",
    "s = a + b",
    "n = 1",
], [
    script("a", "update", "SetValue(n, 2 n)"),
    script("b", "update", "SetValue(n, n + 3)"),
    script("s", "update", "SetValue(n, n - s)"),
    run("StartAnimation(a, b)"),
    animate(1),
    animate(4),
    run("StartAnimation(a, false)"),
    animate(4),
])

cases.case("feedback", [
    "a = Slider(0, 5, 0.01, 1)",
    "A = (0, 0)",
    "n = 0",
], [
    script("a", "update", "SetValue(a, a + 0.25)\nSetCoords(A, a, n)\nSetValue(n, n + 1)"),
    run("StartAnimation(a)"),
    animate(1),
    animate(4),
    script("a", "update", "StartAnimation(a, false)\nSetValue(n, 100)"),
    animate(1),
    animate(3),
])

cases.case("broken", [
    "a = Slider(0, 5, 0.01, 1)",
    "n = 0",
], [
    script("a", "update", "SetValue(n, n + 1)\nSetValue(q, 2)"),
    run("StartAnimation(a)"),
    animate(1),
    animate(3),
    run("RunUpdateScript(a)"),
])

cases.case("ends", [
    "a = Slider(0, 5, 0.5, 1)",
    "n = 0",
    "c = Slider(0, 1)",
    "m = 0",
], [
    script("a", "update", "SetValue(n, n + 1)"),
    script("c", "update", "SetValue(m, m + 1)"),
    animate(4),
    run("StartAnimation(a)"),
    animate(290),
    animate(60),
    run("StartAnimation(c)"),
    animate(29),
    animate(310),
])

cases.case("path", [
    "A = (0, 0)",
    "B = (4, 0)",
    "g = Segment(A, B)",
    "P = Point(g)",
    "n = 0",
    "Q = P + (0, 1)",
], [
    script("P", "update", "SetValue(n, n + 1)"),
    script("Q", "update", "SetCoords(A, 0, n)"),
    run("StartAnimation(P)"),
    animate(1),
])

cases.write()
