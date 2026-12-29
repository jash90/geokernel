"""Writes inputs.json: the cases of SlotProbe.

Each case is a script and steps (see SlotProbe.java). Run `harness.sh slots`
(in the pinned container) afterwards. `f` has the roots pi, 2 pi, 3 pi and
4 pi in [1, b] for b = 4, 7, 10 and 13, and none for b = 2.
"""

import json
import pathlib

START = ["k = 2", "P = (1, 1)", "b = 10", "f(x) = sin(x)"]
ROOTS = "Roots(f, 1, b)"
EXTREMA = "Extremum(g, 1, b)"
CROSSINGS = "Intersect(f, h, 1, b)"

cases = []


def add(name, script, *steps):
    cases.append({"id": name, "script": script, "steps": list(steps)})


def b(value):
    return f"SetValue(b, {value})"


# What reads the points of the command, by the name of the case.
READERS = {
    "nothing": [],
    "third": ["n = x(C)"],
    "second": ["n = x(B)"],
    "first": ["n = x(A)"],
    "third-and-number": ["n = x(C) + k"],
    "second-and-third": ["n = x(B) + x(C)"],
    "first-and-third": ["n = x(A) + x(C)"],
    "third-and-bound": ["n = x(C) + b"],
    "chain": ["n = x(C)", "m = n + 1"],
    "point": ["Q = C + (1, 1)"],
    "midpoint": ["M = Midpoint(B, C)"],
    "line": ["L = Line(P, C)"],
    "cell": ["A1 = x(B)"],
    "defined": ["t = IsDefined(C)"],
}
# The inputs of a slider that read a point.
SLIDERS = {
    "speed": "d = Slider(0, 5, 0.1, k x(C))",
    "own-speed": "d = Slider(0, 5, 0.1, x(C))",
    "defined-speed": "d = Slider(0, 5, 0.1, If(IsDefined(C), 1, 0))",
    "step": "d = Slider(0, 5, x(C))",
    "lower-end": "d = Slider(k x(C), 40)",
    "upper-end": "d = Slider(0, k x(C))",
}

# The reader through two reads of the file, with the root lost and back.
for name, reader in READERS.items():
    for lost in (2, 4, 7):
        add(f"roots-{name}-{lost}", [*START, ROOTS, *reader], b(lost), "reopen", b(10),
            "SetValue(k, 5)", b(2), "reopen", b(10), "undo", "redo", "reopen")

# The slider through a read, new roots, undo and redo.
for name, slider in SLIDERS.items():
    for lost in (2, 4, 7):
        add(f"roots-{name}-{lost}", [*START, ROOTS, slider], b(lost), "reopen", b(10), b(13),
            "undo", "redo", b(4), "undo", "undo", "undo", "redo", "reopen", b(10))

# A new object between the command and the point that returns.
for name in ("third", "speed"):
    reader = READERS.get(name) or [SLIDERS[name]]
    add(f"roots-later-object-{name}", [*START, ROOTS, *reader], b(4), "reopen", "Z = (3, 4)",
        b(10), b(13), "undo", "redo", "delete Z", "undo", "reopen")
    add(f"roots-moved-{name}", [*START, ROOTS, *reader], b(4), "reopen", b(10), "move 1 0",
        b(13), "undo", "undo", "redo", "reopen")

# The names of the points: typed, given by the user, taken by another object.
for name, script in {
    "typed-name": ["R = " + ROOTS],
    "free-names": ["A = (2, 3)", ROOTS],
    "two-commands": [ROOTS, ROOTS],
}.items():
    add(f"roots-{name}", [*START, *script], b(4), "reopen", b(10), b(13), "undo", "redo",
        "reopen")

# A line for a point that a slider reads. `k` made behind the command lets
# Construction.replace move the command behind the point.
LATE = [*START[1:], ROOTS, START[0]]
for when, script in {"early": [*START, ROOTS], "late": LATE}.items():
    for name in ("speed", "lower-end", "defined-speed"):
        for line_name, line in {"number": "C = 2", "boolean": "C = true",
                                "point": "C = (3, 2)", "copy": "C = P",
                                "later-input": "C = (k, 2)"}.items():
            for lost in (2, 4, 7):
                add(f"replace-{when}-{name}-{line_name}-{lost}", [*script, SLIDERS[name]],
                    b(lost), "reopen", line, b(13), "reopen", "undo")
            add(f"replace-{when}-{name}-{line_name}-back", [*script, SLIDERS[name]],
                b(4), "reopen", b(10), line, "undo", "redo", b(13), "reopen")

# A line for a point that only the step of a slider reads.
for lost in (2, 4, 7, 10):
    for name, line in {"number": "C = 2", "point": "C = (3, 2)", "copy": "C = P"}.items():
        script = [*START, ROOTS, SLIDERS["step"], "j = 0"]
        add(f"replace-step-{name}-{lost}", script, b(lost), line, "reopen", b(13), "undo")
        add(f"replace-step-{name}-{lost}-read", script, b(lost), "reopen", line, b(13),
            "reopen", "undo")

# The other commands with outputs that go and return in an interval.
KINDS = {
    "roots": [*START, ROOTS],
    "extremum": ["k = 2", "P = (1, 1)", "b = 10", "g(x) = cos(x)", EXTREMA],
    "intersect": [*START, "h(x) = 0", CROSSINGS],
}
for command, script in list(KINDS.items())[1:]:
    for name in ("nothing", "third", "second", "chain", "point", "speed", "step"):
        reader = READERS.get(name, []) or [SLIDERS[name]] if name != "nothing" else []
        for lost in (2, 4, 7):
            add(f"{command}-{name}-{lost}", [*script, *reader], b(lost), "reopen", b(10), b(13),
                "undo", "redo", b(2), "reopen", b(10), "reopen")

# Changes of the document around points that lost their roots. After a read
# without its root the reference lists such a point a second time, so that it
# comes back as a free point without a value when the command or the point is
# deleted and that state is read again. The cases end before such a read.
# `n` reads the
# third point; it stays undefined after a read without that root.
READ = [*START[1:], ROOTS, "n = x(C)"]
FREE = [*START[1:], ROOTS]
STALE = [b(4), "reopen", b(10)]
for name, script, steps in [
    ("rename-lost", READ, [b(4), "reopen", 'Rename(A, "R")', b(13), "undo", "redo", "reopen"]),
    ("rename-stale", READ, [*STALE, 'Rename(P, "V")', b(13), 'Rename(D, "E")', "undo", "undo"]),
    ("update-stale", READ, [*STALE, "UpdateConstruction()", b(4), "reopen", b(10)]),
    ("rename-stale-point", READ, [*STALE, 'Rename(C, "Z")', b(4), b(13), "undo"]),
    ("delete-stale", READ, [*STALE, "delete P", b(13), "undo", "undo"]),
    ("delete-lost", READ, [b(4), "reopen", "delete P", b(10), b(13)]),
    ("delete-reader", READ, [b(4), "reopen", "delete n", b(10), b(13), "undo", "undo", "undo"]),
    ("delete-reader-live", READ, [b(4), "delete n", b(10), b(13), "undo", "undo", "undo"]),
    ("delete-first", READ, [b(4), "reopen", "delete A", b(10)]),
    ("delete-lost-point", READ, [b(4), "reopen", "delete C", b(10), b(13), "undo"]),
    ("second-reader", READ, [b(4), "reopen", "m = x(C)", b(10), b(4), "reopen", b(10)]),
    ("second-reader-stale", READ, [*STALE, "m = x(C)", b(4), b(10), "undo", "redo"]),
    ("taken-name", READ, [b(4), "reopen", "B = (5, 5)", b(10), b(13), "reopen", "undo"]),
    ("taken-first-name", READ, [b(2), "reopen", "A = (5, 5)", b(10), b(13), "reopen", "undo"]),
    ("rebuild-stale", [*READ, "u = 3", "w = u + 1"], [*STALE, "u = P", b(13), "undo"]),
    ("replace-stale", [*READ, "u = 3"], [*STALE, "u = P", b(13), "undo"]),
    ("new-reader", READ, [*STALE, "n = x(C) + 1", b(13), b(4), b(10), "undo"]),
    ("typed-last", FREE, [b(3), b(13), "D = (9, 9)", b(7), "reopen", b(10), b(13), "undo"]),
    ("typed-returned", FREE, [b(4), b(10), "B = (9, 9)", b(13), "undo", "undo", "undo"]),
    ("typed-first", FREE, ["A = (9, 9)", b(4), b(13), "reopen", "undo"]),
    ("typed-number", FREE, ["C = 5", b(4), b(13), "undo", "undo", "undo"]),
    ("typed-beside-reader", [*FREE, "n = x(B)"], ["C = (9, 9)", b(4), b(13), "undo", "undo"]),
    ("typed-copy", FREE, ["C = P", b(4), b(13), "reopen"]),
    ("same", FREE, ["A = Roots(f, 1, b)", b(13), b(4), b(13), "undo", "undo", "undo"]),
]:
    add(f"change-{name}", script, *steps)

# A point that nothing reads any more when the file is read, and a line over a
# point that the command got later.
for command, script in KINDS.items():
    script = [*script, "n = x(C)"]
    for lost in (2, 4):
        add(f"{command}-unread-{lost}", script, b(lost), "delete n", "reopen", b(4), b(10),
            "undo", "undo")
    add(f"{command}-forgotten", script, b(2), "delete n", b(3), b(10), "undo", b(7), "undo",
        "undo", "undo")
    add(f"{command}-forgotten-file", script, b(2), "delete n", b(3), "reopen", b(10))
    # A point that comes back after `delete` is the last object of `Extremum`.
    if command != "extremum":
        add(f"{command}-delete-kept", [*script, "m = x(B)"], b(2), "delete C", b(10), "undo",
            "undo")
    add(f"{command}-delete-lost", script, b(4), "delete C", b(10), "undo", "undo", "undo")
    add(f"{command}-delete-found", script, "delete B", b(4), "undo", "undo")
    add(f"{command}-typed-over", script[:-1], b(13), "D = (9, 9)", b(4), "undo", "undo", "redo")

# The names of points that return: typed ones, new ones, and those that other
# objects took.
for command, script in KINDS.items():
    before, call = script[:-1], script[-1]
    single = ["b = 4" if line == "b = 10" else line for line in before]
    for name, lines, steps in [
        ("typed", [*before, f"R = {call}", "n = x(R_{3})", "m = x(R_{2})"],
         [b(2), b(10), "R_{1} = (8, 8)", b(2), b(10), "reopen", "undo"]),
        ("typed-twice", [*before, f"R = {call}", "n = x(R_{3})"],
         [b(2), b(10), f"R_{{1}} = {call}", b(13), "undo", "reopen"]),
        ("typed-reader", [*before, f"R = {call}", "n = x(R_{3})"],
         [b(4), "delete n", b(10), "undo", "redo"]),
        ("typed-reader-read", [*before, f"R = {call}", "n = x(R_{3})"],
         [b(4), "delete n", "reopen", b(10), "undo"]),
        ("first-taken", [*single, f"A = {call}"],
         [b(10), "n = x(C)", b(2), "A = (1, 1)", b(10), "undo", "redo", "reopen"]),
        ("bare-taken", [*single, call],
         [b(10), "n = x(C)", b(2), "A = (1, 1)", b(10), "undo", "redo", "reopen"]),
        ("read", [*before, f"R = {call}"],
         ["reopen", b(4), b(10), b(4), b(10), "undo", "redo", "reopen"]),
        ("undone", [*before, f"R = {call}"], [b(4), b(10), "undo", "undo", b(4), b(10)]),
        ("read-renamed", [*before, f"R = {call}"],
         ["reopen", 'Rename(R_{2}, "Z")', b(4), b(10), "undo", "undo", "undo", b(4)]),
        ("read-taken", [*before, f"R = {call}"],
         ["reopen", b(4), "R_{3} = (7, 7)", b(10), "undo", "redo", "reopen"]),
        ("read-first-taken", [*before, f"R = {call}", "n = x(R_{3})"],
         ["reopen", b(2), "R_{1} = (7, 7)", b(10), "undo", "redo", "reopen"]),
        ("typed-renamed", [*before, f"R = {call}", "n = x(R_{3})"],
         ['Rename(R_{1}, "Z")', b(2), b(10), 'Rename(R, "Y")', b(2), b(10), "undo", "redo"]),
        ("read-rebuilt", [*before, f"R = {call}", "n = x(R_{3})"],
         ["reopen", b(4), "delete P", b(10), b(4), "delete n", b(10)]),
        ("typed-taken", [*single, f"R = {call}"],
         [b(10), "n = x(B)", b(2), "R = (1, 1)", b(10), "undo", "redo", "reopen"]),
        ("later-taken", [*single, call],
         [b(10), b(4), "B = (5, 5)", b(10), b(13), "reopen", b(4), "undo"]),
        ("renamed", [*script, "n = x(C)"],
         ['Rename(A, "Z")', b(2), b(10), "undo", "redo", "reopen"]),
        ("renamed-read", [*script, "n = x(C)"], ['Rename(A, "Z")', b(2), "reopen", b(10)]),
        ("renamed-later", [*script, "n = x(C)"],
         ['Rename(B, "Z")', b(4), b(10), "undo", "redo", "reopen"]),
        ("renamed-beside", [*script, call],
         [b(4), 'Rename(A, "Z")', b(10), "undo", "redo", "reopen"]),
    ]:
        # `AlgoExtremumMulti` drops one of its empty slots when it is read while
        # another object has the name of the first one.
        if command == "extremum" and name in ("first-taken", "bare-taken", "typed-taken"):
            steps = steps[:5]
        add(f"{command}-names-{name}", lines, *steps)

# Another command took the name of a lost point.
for name, command, other in [("roots", ROOTS, "Intersect(f, h, 1, c)"),
                             ("intersect", CROSSINGS, "Roots(f, 1, c)")]:
    add(f"{name}-name-of-command", ["c = 4", *START, "h(x) = 0", command], b(4),
        f"B = {other}", b(10), "undo", "redo", "reopen")

# Two sliders read two lost points, and one of them stops.
TWO = [*START, ROOTS, "d = Slider(0, 5, x(B))", "e = Slider(0, 5, 0.1, x(C))"]
add("roots-two-sliders", TWO, b(4), "d = Slider(0, 5, 1)", b(3), "undo", "reopen", b(10))
add("roots-two-sliders-undo", TWO, b(4), "d = Slider(0, 5, 1)", "undo", "redo", "reopen", b(10))

# The commands that search the view.
CUBIC = ["b = 4", "p(x) = (x - 1) (x^2 - b) + sin(x) / 10"]
SQUARE = ["b = 4", "p(x) = x^2 - b + sin(x) / 10"]
QUARTIC = ["b = 2", "p(x) = x^4 - b x^2 + sin(x) / 10"]
for name, script, few, many in [
    ("root", [*CUBIC, "Root(p)", "n = x(C)"], -1, 5),
    ("root-second", [*SQUARE, "Root(p)", "n = x(B)"], -4, 5),
    ("root-alone", [*SQUARE, "Root(p)"], -4, 5),
    ("roots", [*CUBIC, "Roots(p)", "n = x(C)"], -1, 5),
    ("extremum", [*QUARTIC, "Extremum(p)", "n = x(C)"], -2, 3),
]:
    add(f"view-{name}", script, b(few), "reopen", b(many), "undo", "redo", b(few),
        *(["delete n"] if "alone" not in name else []), b(many), "reopen", b(few))
add("view-over", [*CUBIC, "Root(p)"], b(-1), "A = Extremum(p)", b(5), "reopen", "undo")

# Lines that take the name of a lost point after a deletion, a read or an undo,
# without a new value of `b` between them, and the undo of such a state.
for command, script in KINDS.items():
    read = [*script, "n = x(C)"]
    call = script[-1]
    for name, lines, steps in [
        ("point", script, [b(4), "delete P", "B = (5, 5)", "Q = (2, 2)", "undo", "redo", b(10),
                           "undo", "reopen", b(10)]),
        ("bare-point", script, [b(4), "delete P", "(5, 5)", "(6, 6)", "(7, 7)", "undo", "undo",
                                "redo"]),
        ("number", script, [b(4), "delete P", "C = 5", "B = C + 1", "undo", "redo", b(13)]),
        ("file", script, [b(4), "reopen", "B = (5, 5)", "Q = (2, 2)", "undo", "redo", b(10)]),
        ("unread", read, [b(4), "delete n", "reopen", "C = (1, 1)", "undo", "redo", "Q = (2, 2)",
                          "undo", b(10)]),
        ("unread-other", read, [b(4), "delete n", "reopen", "B = (5, 5)", "Q = (2, 2)", "undo",
                                "redo", b(10)]),
        ("first-file", [*script, "n = x(A)", "m = x(C)"],
         [b(2), "delete n", "reopen", "A = (1, 1)", "Q = (2, 2)", "undo", "redo"]),
        ("lost", read, [b(4), "delete C", "C = (1, 1)", "Q = (2, 2)", "undo", "undo", "redo",
                        "redo"]),
        ("undone", script, [b(4), "delete P", "undo", "B = (5, 5)", "Q = (2, 2)", "undo", "redo"]),
        ("rename", script, [b(4), "delete P", "B = (5, 5)", 'Rename(B, "V")', "B = (6, 6)",
                            'Rename(A, "W")', "undo", "undo", "redo"]),
        ("replaced", script, [b(4), "delete P", "B = (5, 5)", "B = A + (1, 1)", "undo", "redo",
                              b(10), "undo"]),
        ("command", script, [b(4), "delete P", call, "Q = (2, 2)", "undo", "redo", b(7)]),
    ]:
        # The empty slot that `AlgoExtremumMulti` drops, as above.
        if command == "extremum" and name == "first-file":
            steps = steps[:5]
        add(f"{command}-taken-{name}", lines, *steps)

add("view-taken", ["P = (1, 1)", *CUBIC, "Root(p)"], b(-1), "delete P", "B = (5, 5)", "Q = (2, 2)",
    "undo", "redo", b(5), "undo")

# The points of `ComplexRoot` are complex numbers, also without a name.
add("complex-names", ["ComplexRoot(x^2 + 1)"], "w = z_{1} + 1", "ComplexRoot(x^2 + 4)", "undo",
    "redo", "reopen")
add("complex-name", ["z_{1} = 3", "ComplexRoot(x - 2)"], "ComplexRoot(x^3 - 1)", "undo", "redo")

# Another command of the family over a point: the new points take the names of
# the old ones, the one of the line first.
def c(value):
    return f"SetValue(c, {value})"


for command, call in {"roots": "Roots(f, 1, c)", "extremum": "Extremum(g, 1, c)",
                      "intersect": "Intersect(f, h, 1, c)"}.items():
    script = ["c = 4", *KINDS[command]]
    for name, reader, steps in [
        ("first", [], [f"A = {call}", c(13), c(4), c(13), "undo", "redo", "undo", "undo", "undo"]),
        ("second", [], [f"B = {call}", c(7), c(10), c(13), c(16), c(7), c(16), "reopen", "undo"]),
        ("rename", [], [c(7), f"C = {call}", "M = (2, 2)", 'Rename(M, "V")', c(13), "delete V",
                        c(4), c(13), "undo", "undo"]),
        ("lost-reader", ["n = x(C)"], [f"A = {call}", c(13), "undo", "undo"]),
        ("kept-reader", ["n = x(A)"], [f"A = {call}", c(13), c(4), c(13), "undo", "undo", "undo",
                                       "undo"]),
        ("more", ["n = x(C)"], [c(13), f"A = {call}", c(4), c(13), "undo", "undo", "undo"]),
        ("last", ["n = x(C)"], [c(13), f"C = {call}", c(4), c(13), "undo", "undo", "undo"]),
        ("taken", [], [f"A = {call}", "B = (7, 7)", c(13), "undo", "redo"]),
        ("taken-first", [], [f"B = {call}", "A = (7, 7)", c(13), "undo", "redo"]),
        ("lost-names", [], [b(4), f"A = {call}", c(13), "undo", "undo", "reopen"]),
        ("read-names", [], ["reopen", f"B = {call}", c(13), "undo", c(13), c(4), c(13)]),
        ("only", [], [b(4), "reopen", c(7), f"A = {call}", c(13), "reopen"]),
    ]:
        add(f"{command}-over-{name}", [*script, *reader], *steps)
for name, line in {
    "extremum": "A = Extremum(f, 1, b)",
    "intersect": "B = Intersect(f, h, 1, b)",
}.items():
    script = [*KINDS["intersect"][:-1], ROOTS]
    add(f"over-by-{name}", script, line, b(13), b(4), b(13), "undo", "undo", "undo", "reopen")
    add(f"over-by-{name}-reader", [*script, "n = x(B)"], line, b(13), "undo", "undo", "redo")
SINGLE = ["c = 4", *START[:2], "b = 4", START[3], ROOTS]
add("over-single", SINGLE, c(13), "A = Roots(f, 1, c)", c(16), "undo", "redo", "reopen")
add("over-single-reader", [*SINGLE, "n = x(A)"], c(13), "A = Roots(f, 1, c)", c(16), "undo",
    "undo", "redo")
add("over-constant", [*START, ROOTS], "A = Roots(f, 1, 4)", b(13), "reopen", "undo")

path = pathlib.Path(__file__).with_name("inputs.json")
path.write_text("[\n" + ",\n".join(map(json.dumps, cases)) + "\n]\n")
