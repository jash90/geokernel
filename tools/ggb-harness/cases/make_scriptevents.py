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

# The change event belongs to the symbolic editor. It sees the draft
# before the linked value is replaced. A click is a separate event.
def key(text):
    return {"action": "editor_key", "label": "field", "text": text}


def symbolic():
    return {"action": "symbolic_input", "label": "field", "on": True}


box = ["n = 0", "m = 0", "a = 3", "b = 2", 'T = ""', "field = $inputBox(a, _)"]
change = script("field", "change", 'SetValue(n, n + 1)\nSetValue(T, "%0")')
order = [symbolic(), change, script("n", "update", "SetValue(m, m + 10)"),
         script("field", "click", "SetValue(n, n + 100)")]
for load in ([], [{"action": "reload_ggb"}]):
    cases.case("editor", box, order + load + [key("4"), key("4 +"), key("4 + 2"), click("field"),
                                              key("b + 3"), {"action": "undo"}, {"action": "redo"}])
cases.case("editor", box, [symbolic(), change, key("2"), script("field", "change", ""),
                           key("3"), run('SetValue(field, "4")'), click("field")])
cases.case("editor", box, [symbolic(), change, script("field", "change", "SetValue(n, a + 1)"),
                           key("22"), run('SetValue(field, "7")'), key("11")])
for source, texts in [
        ("a = 3", ["", "?", "5", "2 +", "2 + 1", "b + 2", "zz", "x", "true", "(1, 2)", "2pi", "30°"]),
        ("a = 30°", ["20", "20°", "2 +", "b + 2", "true", "3/2"]),
        ("a = true", ["", "?", "1", "false", "true", "b > 1", "b", "x"]),
        ("A = (0, 0)", ["", "(1, 2)", "(?, 2)", "(1, )", "3", "(b, b)", "zz"]),
        ("v = (1, 0)", ["{{1},{2}}", "{{?},{2}}", "{{1},{}}", "{{3},{?}}", "{{b},{b}}"]),
        ("f(x) = x^2", ["x", "x + b", "3", "2 +", "true", "(1, 2)"]),
        ("l: y = 2 x", ["x + 1", "f(x)=x + 2", "x = 2", "3", "true", ""]),
        ("l = {1, 2}", ["1,2", "", "2,", "true", "{3,4}", "b,2"]),
        # The special editor serializes empty matrix entries as placeholders.
        ("l = {{1, 2}, {3, 4}}", ["{{1,2},{3,4}}", "{{1,?},{,}}", "{{2,?},{?,?}}", "{{?,?},{?,?}}"])
]:
    label = source[0]
    # Create the control as a user would. A new InputBox is symbolic,
    # whereas the internal $inputBox line alone also serves older files.
    cases.case("editor", ["b = 2", "n = 0", source],
               [run(f"field = InputBox({label})"), script("field", "change", "SetValue(n, n + 1)")]
               + [key(t) for t in texts])

# The symbolic editor stores the submission itself. A click is a
# separate event. The change script has not saved an undo step.
cases.topic("submit")
for drafts in (["4", "4+", "4+2"], ["b+3"], ["4+"], ["1 2"], ["3"]):
    submit = {"action": "editor_submit", "label": "field", "text": drafts[-1]}
    cases.case("submit", box, order + [key(t) for t in drafts]
               + [submit, {"action": "undo"}, {"action": "redo"}])
cases.case("submit", box, order + [key("5"), key("52"), {"action": "undo"}, {"action": "redo"}])
cases.case("submit", box, order + [key("5"), key("52"), click("field"),
                                  {"action": "undo"}, {"action": "redo"}])
cases.case("submit", box, [symbolic(), script("field", "change", "SetValue(b, b + 1)"),
                           key("b + 2"), {"action": "editor_submit", "label": "field", "text": "b + 2"},
                           {"action": "undo"}, {"action": "redo"}])
cases.case("submit", box, [symbolic(), script("field", "change", "SetValue(zmissing, 4)"),
                           key("2"), change, key("3")])

# An existing number and an expression using it differ for an angle.
# Read the result also as a dependency, and reload after undo/redo.
for expr in ["b", "(b)", "+b", "-b", "b + 0", "b * 1", "b + 2", "b°", "u", "u + 1", "2 + 3",
             "2", "2 / 3", "pi/2", "45°", "10° + 20°", "pi", "0", "7", "-2", "2^3"]:
    cases.case("submit", ["b = 2", "u = 45°", "a = 30°", "n = 0"],
               [run("field = InputBox(a)"), script("field", "change", "SetValue(n, n + 1)"),
                key(expr), {"action": "editor_submit", "label": "field", "text": expr},
                {"action": "undo"}, {"action": "redo"}, run("SetValue(b, 5)"),
                {"action": "reload_ggb"}])

# The active editor supplies the serialized draft and validation result
# to GgbScript. The linked value remains unchanged until submission.
cases.topic("placeholders")
for label, initial, drafts in [
        ("a", "a = 3", ["5", "5+", "5+2", "b+1", "true", ""]),
        ("A", "A = (1, 2)", ["(3,4)", "(?,2)", "(3,)", "1"]),
        ("l", "l = {1, 2}", ["1,2", "3,4", "b,2", "true"]),
        ("u", "u = (1, 2)", ["{{1},{2}}", "{{?},{3}}", "{{b},{1}}"]),
        ("a", "a = 3", ["3/2", "3 / 2", "1+2/3", "2/b+1", "b/(2+1)", "(2+1)/3", "-1/2",
                         "3*2/4", "1/2/3", "3/", "1/(", "b^2", "2^3^4", "b^(1+2)", "2²"]),
        ("a", "a = 3", ["sqrt(4)", "sqrt()", "sin()", "sin(2)", "1+()", "2()", "(,)", "1..", "2,3"]),
        ("A", "A = (1, 2)", ["(,)", "(, 2)", "(3, )", "(random(),2)", "(1/2,2^2)", "(,sqrt())"]),
        ("u", "u = (1, 2)", ["{{1}, {2}}", "{{1},{}}", "{{1/2},{b^2}}", "(3,4)"]),
        ("a", "a = 3", ["2^", "2^()", "2^-3", "2^(-3)", "2^10", "2^3/4", "3/2^2", "2x/3",
                         "3/(2/3)", "3/()", "/2", "sin(2)/3", "2/-3", "2 1/2", "1.5/2.5"]),
        ("a", "a = 3", ["1 2", "2,3", "3 + 1", "3 + 1 / 2", "2^ 3", "3^b", "1 / b", "2x^2",
                         "sqrt(1/2)", "2+sqrt(2^2)", "a_1", "a_{1}", "pi", "30°", "2^3*5"]),
]:
    cases.case("placeholders", [initial, "b = 2", 'T = ""', "ok = false", "n = 0"],
               [run(f"field = InputBox({label})"),
                script("field", "change", 'SetValue(T, "%0:%1")\nSetValue(ok, %2)\nSetValue(n, n + 1)')]
               + [key(text) for text in drafts])

for source, drafts in [
        ("a = 30°", ["b", " b ", "(b)", "+b", "-b", "b + 0", "b*1", "a", "x", "pi", "u", "b°", "2", "7/"]),
        ("a = 3", ["b", "b + 1", "u", "30°", "a", "(a)", "2^"]),
        ("A = (0, 0)", ["b", "(b)", "b + 0", "1", "(1,2)", "A", "B", "u", "l"]),
        ("f(x) = x^2", ["b", "a", "f", "b+1", "(b)", "u", "l", "B", "sin(x)"]),
    ]:
    cases.case("placeholders", [source, "b = 2", "u = 45°", "B = (1, 0)", "l = {1, 2}",
                               'T = ""', "ok = false", "n = 0"],
               [run("field = InputBox(" + source[0] + ")"),
                script("field", "change", 'SetValue(T, "%0:%1")\nSetValue(ok, %2)\nSetValue(n, n + 1)')]
               + [key(text) for text in drafts])

# Drive MathFieldInternal, including the actual Desktop listener. The
# text is the draft after the key, before automatic degree insertion.
cases.topic("typing")
for initial, keys, drafts in [
        ("a = 3", ["5", "+", "2"], ["5", "5+", "5+2"]),
        ("a = 3", ["5", "2", "Left", "9", "Right", "Backspace"], ["5", "52", "52", "592", "592", "59"]),
        ("a = 3", ["4", "Backspace", "2", "Delete"], ["4", "", "2", "2"]),
        ("a = 3", ["2", "^", "3"], ["2", "2^()", "2^(3)"]),
        ("a = 3", ["3", "/", "2"], ["3", "3/()", "3/(2)"]),
        ("a = 30°", ["4", "5", "0"], ["4", "45°", "450°"]),
        ("a = 30°", ["4", "Right", "Backspace", "5"], ["4", "4°", "4", "45"]),
        ("a = 30°", ["-", "5"], ["-", "-5"]),
        ("a = 30°", ["1", ".", "5"], ["1", "1.°", "1.5°"]),
        ("a = 30°", ["b", "+", "2"], ["b", "b+", "b+2"]),
]:
    final = drafts[-1]
    if initial.endswith("°") and final in ("45", "-5"):
        final += "°"
    cases.case("typing", [initial, "b = 2", 'T = ""', "ok = false", "n = 0"],
               [run("field = InputBox(a)"),
                script("field", "change", 'SetValue(T, "%0:%1")\nSetValue(ok, %2)\nSetValue(n, n + 1)')]
               + [dict(key(text), key=press) for press, text in zip(keys, drafts, strict=True)]
               + [{"action": "editor_submit", "label": "field", "text": final},
                  {"action": "undo"}, {"action": "redo"}])

# Repeated submission after the class of a linked object changes.
def submit_field(value):
    return {"action": "editor_submit", "label": "field", "text": value}


for first, second in [("b + 1", "45°"), ("b + 1", "30° + b°"), ("2 + 3", "45°"),
                      ("b°", "b + 1"), ("b + 1", "b"), ("2 + 3", "b°")]:
    cases.case("resubmit", ["b = 2", "a = 30°", "n = 0"],
               [run("field = InputBox(a)"), script("field", "change", "SetValue(n, n + 1)"),
                key(first), submit_field(first), key(second), submit_field(second),
                {"action": "undo"}, {"action": "redo"}, run("SetValue(b, 5)"),
                {"action": "reload_ggb"}])

for value in ["2 + 3", "45° + 15°", "pi/2"]:
    cases.case("resubmit", ["a = 30°", "n = 0"],
               [run("field = InputBox(a)"), script("field", "change", "SetValue(n, n + 1)"),
                key(value), submit_field(value), run("SetValue(a, 90°)"), {"action": "reload_ggb"},
                {"action": "undo"}, {"action": "redo"}])

for draft in ["hello", "A", "1 + 1", "a%2b", "π"]:
    cases.case("resubmit", ['a = "old"', 'T = ""', "A = (1, 0)", "ok = false", "n = 0"],
               [run("field = InputBox(a)"),
                script("field", "change", 'SetValue(T, "%0:%1")\nSetValue(ok, %2)\nSetValue(n, n + 1)'),
                key(draft), submit_field(draft), {"action": "undo"}, {"action": "redo"},
                {"action": "reload_ggb"}])
cases.write()
