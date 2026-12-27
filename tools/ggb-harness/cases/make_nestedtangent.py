#!/usr/bin/env python3
"""Which tangent a nested command uses on an edit and on reading a file."""

from caselib import Cases, mv, num, pt, setn
cases = Cases("nestedtangent")
case = cases.case
reload, undo, redo = {"action": "reload_ggb"}, {"action": "undo"}, {"action": "redo"}
def delete(label):
    return {"action": "delete", "label": label}
def redefine(line):
    return {"action": "redefine", "line": line}
def play(label, frames):
    return [{"action": "animation", "label": label, "playing": True},
            {"action": "animate", "frames": frames, "fps": 10},
            {"action": "animation", "label": label, "playing": False}]
def nested(*reader):
    return [pt("Y", 6, 6), "a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, 1)", "P = (a + 2, 0.5)",
            pt("Q", 2, 1), *reader, pt("Z", 5, 5)]
exchange = [setn("a", -2), reload, setn("a", 0), setn("a", -4)]
readers = (["R = Reflect(Q, Tangent(P, c))"], ["X = Intersect(Tangent(P, c), yAxis)"],
           ["l = {Tangent(P, c)}", "R = Reflect(Q, Element(l, 1))"])
for reader in readers:
    s = nested(*reader)
    case("exchange", s, exchange + [undo, redo, undo])
    case("exchange", s, exchange + [delete("Z"), undo, setn("a", -3)])
    case("exchange", s, exchange + [reload, setn("a", -3), setn("a", 1)])
    case("plain", s, [setn("a", 1), setn("a", -4), setn("a", 1), undo, undo, redo])
    case("plain", s, [setn("a", 1), setn("a", -4), reload, setn("a", 1)])
    # an object before the pair goes: the hidden objects after it move up
    case("before", s, exchange + [delete("Y"), setn("a", -3), undo, setn("a", -3)])
    case("redefined", s, exchange + [redefine("O = (0, 0.25)"), setn("a", -3)])
    case("redefined", s, exchange + [redefine("P = (a + 2, 0.25)"), setn("a", -3)])
    case("redefined", s, exchange + [redefine("Q = (2, a)"), setn("a", -3)])
    case("played", s, [setn("a", -5)] + play("a", 40) + [delete("Y"), delete("Z"), undo, undo])
# a named pair next to a hidden one, and one line of a pair that gets another definition
both = nested("g = Tangent(P, c)", "R = Reflect(Q, g_1)", "S = Reflect(Q, Tangent(P, c))")
case("both", both, exchange + [delete("Y"), setn("a", -3), undo])
case("both", both, exchange + [redefine("O = (0, 0.25)"), setn("a", -3)])
own = nested("g = Tangent(P, c)", "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)")
case("own", own, exchange + [redefine("g_1 = Line(O, Q)"), setn("a", -3), redefine("O = (0, 0.25)"), setn("a", -2.9)])
case("own", own, exchange + [redefine("g_2 = Line(O, Q)"), setn("a", -3), redefine("O = (0, 0.25)"), setn("a", -2.9)])
case("own", own, exchange + [redefine("g_1 = Line(O, Q)"), delete("Y"), undo, reload, setn("a", -3)])
# Reading an outer pair must use the inner one as it is read from the file.
for centre in ("(0, 0)", "(4, 3)", "(-2, 1)", "(1, -3)"):
    s = nested(f"d = Circle({centre}, 0.5)", "S = Reflect(Q, Tangent(Reflect(Q, Tangent(P, c)), d))")
    case("inner", s, exchange + [delete("Z"), undo, redo, undo, reload, setn("a", -3)])
    case("inner", s, exchange + [reload, setn("a", 1), undo, redo])
# A second tangent appears and disappears as the point crosses the circle.
for x in (2, 1, 0):
    for member in ("Tangent(P, c)", "1, Tangent(P, c), 2"):
        s = [pt("O", 0, 0), "c = Circle(O, 1)", pt("P", x, 0), f"l = {{{member}}}", "n = Length(l)"]
        steps = [mv("P", k, 0) for k in (3, 1, 0, -2, -1, 4)]
        case("change", s, steps)
        case("change", s, steps[:2] + [reload] + steps[2:3] + [reload] + steps[3:])
for reader in readers:
    s = nested(*reader)
    case("changed", s, exchange + [mv("Q", 2, 3), setn("a", -3)])
    case("changed", s, exchange + [redefine("Q = (2, 3)"), setn("a", -3)])

# A free point without readers and one with readers take different
# redefinition paths. Check the nested pair in each case.
for reader in readers:
    for extra in ([], ["V = Midpoint(Y, Z)"]):
        s = nested(*reader) + extra
        case("unrelated", s, exchange + [redefine("Z = (5, 6)"), setn("a", -3), undo, redo, reload])
        case("unrelated", s, exchange + [redefine("Z = (a, 6)"), setn("a", -3), undo, redo, reload])

# The middle pair can be the only one exchanged. A second reader of the
# result must agree on all three hidden lines at once.
for mask in range(8):
    s = [pt("O", 0, 0), "c = Circle(O, 1)", pt("Q", 2, 1)]
    body = "Q"
    for i in range(3):
        s.append(pt(f"P{i}", 0, 0.25 * (i + 1)))
        body = f"Reflect({body}, Tangent(P{i}, c))"
    s.extend([f"R = {body}", "S = Midpoint(Q, R)"])
    steps = [reload]
    for i in range(3):
        if mask & (1 << i):
            steps.append(mv(f"P{i}", 2, 0.25 * (i + 1)))
        steps.append(mv(f"P{i}", -2, 0.25 * (i + 1)))
    case("triple", s, steps + [reload, mv("Q", -2, 3), undo, redo])

# A pair at the point of contact loses its second line on a file read.
# Rebuilding the document can do the same, even for an unrelated edit.
base = ["r = 3", pt("O", 0, 0), "d = Circle(O, r)", "c = Circle(O, 1)",
        "P = Point(d)", "g = Tangent(P, c)"]
other = [pt("J", 7, 7), "j = Circle(J, 1)", "U = Point(j)", "V = U + (1, 0)"]
images = [pt("Q", 2, 1), "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"]
replace = redefine("V = U + (2, 0)")
touch, away = setn("r", 1), setn("r", 3)
for children in ([], images, images + ["L = Locus(R, P)", "M = Locus(S, P)"]):
    for extra in ([], ["N = 2 V"], ["N = Locus(V, U)"]):
        s = base + children + other + extra
        for steps in ([touch, replace, away], [touch, reload, away], [replace, touch, away]):
            case("touch", s, steps + ([mv("Q", 1, 1)] if children else []))

# Undo the replacement itself, including loss and recovery of a sibling
# and a transitive reader. Also edit again after an unrelated restoration.
for i, child in ((1, "S"), (2, "R")):
    steps = exchange + [redefine(f"g_{i} = Line(O, Q)"), undo, redo, undo, setn("a", -3)]
    case("restore", own + [f"T = Midpoint(Q, {child})"], steps)
for reader in readers:
    s = nested(*reader)
    case("restore", s, exchange + [delete("Y"), undo, setn("a", -3)])
    for extra in ([], ["V = Midpoint(Y, Z)"]):
        for line in ("Z = (5, 6)", "Z = (a, 6)"):
            case("restore", s + extra, exchange + [redefine(line), undo, redo, setn("a", -3)])
for children in ([], images, images + ["L = Locus(R, P)", "M = Locus(S, P)"]):
    for extra in ([], ["N = 2 V"], ["N = Locus(V, U)"]):
        case("restore", base + children + other + extra, [touch, replace, undo, redo, away])

# After an undo a deleted label can be live again.
for entry in cases.cases:
    actions = [step["action"] for step in entry["steps"]]
    if entry["id"].startswith("nestedtangent-restore-") or ("delete" in actions and "undo" in actions):
        entry["track_live_labels"] = True

cases.write()
