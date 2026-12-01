"""GGBScript: the commands that make controls and sliders, that set an element
of a list, and the media commands that change nothing here."""

from caselib import Cases
from scriptlib import click, look, run, script

cases = Cases("scriptobjects")

OBJECTS = [
    "A = (1, 2)",
    "B = (4, 6)",
    "n = 3",
    "t = \"text\"",
    "b = true",
    "l = {1, 2, 3}",
]

cases.case("button", OBJECTS, [
    script("A", "click", "Button()\nOK = Button(\"Start\")"),
    click("A"),
    look("button1", "caption", "visible", "label_shown"),
    look("OK", "caption", "visible", "label_shown"),
    run("Button(t)"),
    run("Button(1)"),
    run("Button(\"a\", \"b\")"),
    run("c = Button(\"x\" + n)"),
    look("c", "caption"),
    {"action": "undo"},
    {"action": "redo"},
])

cases.case("checkbox", OBJECTS, [
    script("A", "click", "Checkbox()\nc = Checkbox(\"Show\")"),
    click("A"),
    look("c", "caption", "visible", "label_shown"),
    run("d = Checkbox({A, B})"),
    look("A", "condition"),
    look("d", "visible", "label_shown", "caption"),
    run("e_1 = Checkbox(\"Both\", {A, n, B})"),
    look("A", "condition"),
    look("n", "condition"),
    look("e_1", "visible", "label_shown", "caption"),
    run("SetValue(e_1, false)"),
    look("A", "visible"),
    run("b = Checkbox(\"Again\")"),
    look("b", "caption", "label_shown"),
    run("Checkbox(1)"),
    run("Checkbox(\"x\", A)"),
    run("Checkbox(A, {A})"),
    run("Checkbox(\"x\", {A}, 1)"),
    {"action": "undo"},
    {"action": "redo"},
])

cases.case("textfield", OBJECTS, [
    script("A", "click", "Textfield()\nInputBox(n)"),
    click("A"),
    run("f = Textfield(t)"),
    look("f", "input_link"),
    run("InputBox(n + 1)"),
    run("InputBox(2)"),
    run("InputBox(n, t)"),
    run("g = InputBox(A)"),
    look("g", "input_link"),
    {"action": "undo"},
    {"action": "redo"},
])

SLIDER = ("visible", "label_shown", "slider_width", "horizontal", "interval", "animating", "random",
          "label_mode")

cases.case("slider", OBJECTS, [
    script("A", "click", "p = Slider(0, 10)\nq = Slider(-1, 1, 0.5, 2, 150)"),
    click("A"),
    look("p", *SLIDER),
    look("q", *SLIDER),
    run("r = Slider(0, 5, 1, 1, 100, true)"),
    look("r", "animating", "random"),
    run("u = Slider(0, 5, 1, 1, 100, false, false)"),
    look("u", *SLIDER),
    run("v = Slider(0, 5, 1, 1, 100, false, true, true)"),
    look("v", *SLIDER),
    run("w = Slider(0, 5, 1, 1, 100, false, true, false, true)"),
    look("w", *SLIDER),
    run("g = Slider(0, n, 0.1, 1, 80, b, b, false, false)"),
    look("g", "animating", "random"),
    run("n = Slider(0, 2, 0.1, 1, 80)"),
    look("n", *SLIDER),
    run("Slider(1)"),
    run("Slider(1, t)"),
    run("Slider(1, 2, 3, 4, 5, 6)"),
    run("Slider(1, 2, 3, 4, 5, false, 7)"),
    run("Slider(1, 2, 3, 4, A)"),
    run("Slider(1, 2, 3, 4, 5, false, true, false, false, 1)"),
    run("Slider(0, 7, 1, 1, 90)"),
    {"action": "undo"},
    {"action": "redo"},
])

cases.case("slidervalue", ["m = 4", "k = 2 m", "A = (1, 1)"], [
    script("A", "click", "s = Slider(2, 8, 1, 1, 100)"),
    click("A"),
    run("m = Slider(0, 3, 1, 1, 100)"),
    run("c = Slider(5, 2, 1, 1, 100)"),
    run("x_1 = Slider(m, k, 1, 1, 100)"),
    run("SetValue(m, 1)"),
])

cases.case("listelement", OBJECTS + [
    "e = {A, B}", "g = {1, n, \"a\"}", "h = {}", "s = Sum(l)", "d = l + 1",
], [
    script("A", "click", "SetValue(l, 2, 10)\nSetValue(l, 4, 20)"),
    click("A"),
    run("SetValue(l, 0, 1)"),
    run("SetValue(l, 6, 1)"),
    run("SetValue(l, 1, n)"),
    run("SetValue(l, 1.9, 7)"),
    run("SetValue(h, 1, 5)"),
    run("SetValue(d, 1, 5)"),
    run("SetValue(n, 1, 5)"),
    run("SetValue(l, A, 5)"),
    run("SetValue(l, t, 5)"),
    run("SetValue(g, 1, 4)"),
    run("SetValue(l, 1, 2, 3)"),
    {"action": "undo"},
    {"action": "redo"},
])

cases.case("undefined", [
    "a = 2", "b = 2 a", "A = (a, 1)", "t = \"x\" + a", "c = b + 1",
    "f(x) = a x",
], [
    run("SetValue(b, ?)"),
    run("SetValue(A, ?)"),
    {"action": "undo"},
    {"action": "redo"},
    run("SetValue(a, 3)"),
])

cases.case("seed", OBJECTS, [
    run("SetSeed(3)"),
    run("SetSeed(b)"),
    run("SetSeed(n)"),
    run("SetSeed(t)"),
    run("SetSeed(A)"),
    run("SetSeed()"),
    run("SetSeed(1, 2)"),
    run("StartRecord()"),
    run("StartRecord(b)"),
    run("StartRecord(false)"),
    run("StartRecord(1)"),
    run("StartRecord(t)"),
    run("StartRecord(true, false)"),
    run("ReadText(t)"),
    run("ReadText(\"x\" + n)"),
    run("ReadText(1)"),
    run("ReadText()"),
    run("ReadText(t, t)"),
    run("PlaySound(60, 1)"),
    run("PlaySound(t)"),
    run("PlaySound(b)"),
    run("PlaySound(60, 1, 2)"),
])

cases.write()
