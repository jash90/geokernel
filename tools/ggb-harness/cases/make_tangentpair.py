#!/usr/bin/env python3
"""Writes cases/tangentpair.json: which of two tangents is the first one.

A file opened without tangent points starts without an order of the two
tangents. The first update that finds two points takes the natural one, and
the next update fixes it. `R` and `S` show the order.

New cases go at the end of their topic and new topics at the end of the file,
so that existing ids keep their meaning.
"""

from caselib import Cases, mv, num, pt, setn

cases = Cases("tangentpair")
case = cases.case
reload = {"action": "reload_ggb"}


def pair(*tangent):
    return ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, 1)", *tangent, pt("Q", 2, 1),
            "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"]


# P is in the circle when the file is opened
through = pair("P = (a + 2, 0.5)", "g = Tangent(P, c)")
# P moves to the right, where the pair gets its first two points, and across
# to the left: the two points change places
case("point", through, [setn("a", -2), reload, setn("a", 0), setn("a", -4)])
# the circle leaves P in small steps
case("point", through, [setn("a", -2), reload] + [mv("O", 0, y / 5) for y in range(1, 12)])

# tangents parallel to a line that is undefined when the file is opened
along = pair("l = Line(O, (a, 3 sqrt(n)))", "g = Tangent(l, c)")
case("line", [num("n", 1)] + along, [setn("a", 4), setn("n", -1), reload, setn("n", 1), setn("a", -4)])

# The rest is about both changing in one step and about keeping the order. The
# conic of these pairs moves with the slider, or an object before the pair does.
undo, redo = {"action": "undo"}, {"action": "redo"}
exchange = [setn("a", -2), reload, setn("a", 0), setn("a", -4)]


def redefine(line):
    return {"action": "redefine", "line": line}


def delete(label):
    return {"action": "delete", "label": label}


def moving(conic, *before):
    return ["a = Slider(-5, 5, 0.1)", num("n", 1), pt("O", 0, 0), *before, f"c = {conic}", "P = (a + 2, 0.5)",
            "g = Tangent(P, c)", pt("Q", 2, 1), "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)", pt("Z", 5, 5)]


# the slider moves P and changes the conic, or only the end of an arc
jump = [setn("a", -2), reload, setn("a", 1), setn("a", -5)]
for conic in ["Circle(O, sqrt(2 - a) / 2)", "Ellipse((-0.5, 0), (0.5, 0), 1 - a / 10)", "Circle((0, (a + 2) / 2), 1)"]:
    case("both", moving(conic), jump)
case("both", moving("CircularArc(O, (r, 0.1r), (r, -0.1r))", "r = sqrt(2 - a) / 2"), jump)
case("both", moving("CircularArc(O, (1, 0.1), (1, a / 50 - 0.2))"), exchange)
case("both", [num("n", 1), "a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "l = Line(O, (a, 3 sqrt(n)))",
              "c = Circle(O, 1 + a / 10)", "g = Tangent(l, c)", pt("Q", 2, 1), "R = Reflect(Q, g_1)",
              "S = Reflect(Q, g_2)"], [setn("a", 4), setn("n", -1), reload, setn("n", 1), setn("a", -4)])

# the exchanged pair after an undo and a redo, after the deletion of another
# object and in a stored document
unit = moving("Circle(O, 1)")
kept = [{"action": "reload"}, mv("Z", 6, 5), undo, redo, delete("Z")]
case("kept", unit, exchange + [undo, redo] + kept)
case("kept", moving("Circle(O, sqrt(2 - a) / 2)"), jump + kept)
case("kept", unit, exchange + [setn("a", -2), delete("Z"), setn("a", -4)])


# neither the order of the pair nor that of an undo step is lost with frames
def play(label, frames):
    return [{"action": "animation", "label": label, "playing": True},
            {"action": "animate", "frames": frames, "fps": 10}]


case("played", moving("Circle((0, (a + 2) / 2), 1)"),
     [setn("a", -2), reload, setn("a", -4)] + play("a", 33) + [delete("Z")])
case("played", unit + ["b = Slider(0, 10, 0.1)"], exchange[:3] + play("b", 3) + [setn("a", -4), undo, redo])

# a script that runs before the tangents move
script = {"action": "set_script", "label": "a", "event": "update", "text": "SetValue(m, 1)"}
case("scripted", unit + ["m = 1"], [setn("a", -2), reload, script, setn("a", 0), setn("a", -4), delete("Z")])

# Another constant goes into the command there is, and the pair goes on. Any
# other definition of an object before the pair is read from a file, where a
# point or line starts at its old place and a conic does not.
case("redefined", unit, exchange + [redefine("c = Circle(O, 1.1)"), setn("a", -4.1)])
case("redefined", moving("Circle(O, 1 n)"), exchange + [redefine("c = Circle(O, 1.1 n)"), setn("a", -4.1)] + kept)
case("redefined", unit, exchange + [redefine("P = (a + 2, 0.4 + n / 10)"), setn("a", -4.1)])
case("redefined", unit, exchange[:-1] + [redefine("P = (-2, 0.5)"), delete("Z")])


# T of the pair g follows the first tangent of the pair h
def chain(b, conic="Circle(O, 1 n)"):
    return ["a = Slider(-5, 5, 0.1)", num("n", 1), pt("O", 0, 0), pt("B", *b), "i = Circle((0, -3), n)",
            "P = (a + 2, -2.5)", "h = Tangent(P, i)", "T = Reflect(B, h_1)", f"c = {conic}", "g = Tangent(T, c)",
            pt("Q", 2, 1), "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)", "V = Reflect(Q, h_1)", pt("Z", 5, 5)]


case("chain", chain((3, 0)), exchange + kept + [setn("a", -4.1)])
case("chain", chain((3, 0)), exchange + [redefine("c = Circle(O, 1.1 n)"), setn("a", -4.1)])
case("chain", chain((-5.4, -4.8)), exchange + [redefine("c = Circle(O, 1.1 n)"), setn("a", -1.1)])
case("chain", chain((3, 0)), exchange + [redefine("i = Circle((0, -3), 1.1 n)"), setn("a", -4.1)] + kept)
case("chain", chain((0, -6)), exchange + [redefine("T = Reflect((0, -5.9), h_1)"), setn("a", 1)])

# an intersection point starts at the old point it replaces
crossing = ["a = Slider(-5, 5, 0.1)", "k = Line((0, 2.5), (1, 2.5))", "v = Circle((a, 2.5), 3)", "T = (a - 3.3, 2.4)",
            "c = Circle(T + (0.5, -2.5), 1)", "g = Tangent(T, c)", pt("Q", 2, 1), "R = Reflect(Q, g_1)",
            "S = Reflect(Q, g_2)"]
case("crossing", crossing, [setn("a", -1), reload, redefine("T = Intersect(k, v, 1)"), setn("a", 3)])
# A file has the order in the lines of the pair: the reader exchanges the
# points when the first one is not on the first line.
after = [reload, setn("a", -4.1), reload, setn("a", 0)]
case("saved", unit, exchange + after)
case("saved", moving("Ellipse((-0.5, 0), (0.5, 0), 1 - a / 10)"), jump + after)
case("saved", moving("CircularArc(O, (1, 0.1), (1, a / 50 - 0.2))"), exchange + after)
case("saved", [num("n", 1)] + along,
     [setn("a", 4), setn("n", -1), reload, setn("n", 1), setn("a", -4), reload, setn("a", -3)])
case("saved", chain((3, 0)), exchange + after)
case("saved", unit, exchange + [reload, redefine("c = Circle(O, 1 n)"), setn("a", -4.1), delete("Z")])


# A point that comes onto the conic keeps two tangents until a file is read,
# which makes one. The other one is back when the point leaves.
def onto(conic, x, y):
    return [pt("O", 0, 0), f"c = {conic}", pt("P", 2, 0.5), "g = Tangent(P, c)", pt("Q", 2, 1),
            "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)", pt("Z", 5, 5)], [mv("P", x, y), mv("Z", 6, 5)]


for conic, x, y in [("Circle(O, 1)", 1, 0), ("Ellipse((-1, 0), (1, 0), 1.5)", 1.5, 0), ("Parabola((0, 1), y = -1)", 2, 1)]:
    objects, steps = onto(conic, x, y)
    for read in [[undo, redo], [reload, delete("Z")]]:
        case("onto", objects, steps + read + [mv("P", -2, -0.5)])

# Only the point of the second tangent is on the arc. A file gives it to the
# first one.
objects, steps = onto("CircularArc(O, (-0.342, -0.94), (-0.94, -0.342))", -2, 0.5)
for read in [[reload], [undo, redo], [{"action": "reload"}]]:
    case("lone", objects, steps + read + [mv("P", -2, -0.5), mv("P", -2.1, -0.5)])

# A definition after the slider is stopped: neither its frames nor what they
# made of the pair is in the journal.
def stopped(frames):
    return play("a", frames) + [{"action": "animation", "label": "a", "playing": False}]


orbit = ["a = Slider(-5, 5, 0.1)", num("n", 1), pt("O", 0, 0), "c = Circle(O, n)", "P = (4 cos(a), 4 sin(a))",
         "g = Tangent(P, c)", pt("Q", 2, 1), "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"]
both = ["a = Slider(-5, 5, 0.1)", pt("O", 0, 0), "c = Circle(O, sqrt(6 - a) / 2)", "P = O + (a, 1.5)",
        "g = Tangent(P, c)", "l = Line(O, (a, 3))", "h = Tangent(l, c)", pt("Q", 2, 1), "R = Reflect(Q, h_1)",
        "S = Reflect(Q, h_2)"]
case("stopped", orbit, stopped(16) + [redefine("O = (0.1, 0.1 n)"), reload, setn("n", 1.1)])
case("stopped", both, stopped(1) + [redefine("P = (1, 0)"), reload, setn("a", 1)])

# the same value again decides an order that is open
grown = ["a = Slider(-5, 5, 0.1)", num("n", 1), pt("O", 0, 0), "c = Circle(O, n)", "P = O + (a, 1.5)",
         "g = Tangent(P, c)", pt("Q", 2, 1), "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"]
again = [setn("a", -2.5), setn("a", -2.5), setn("a", 5)]
case("again", grown, [setn("n", 2), setn("n", 3), undo] + again)
case("again", grown, [setn("n", 2), reload] + again)


def run(line):
    return {"action": "run", "line": line}


free = [pt("O", 0, 0), "c = Circle(O, 1)", pt("P", 2, 0.5), "g = Tangent(P, c)", pt("Q", 2, 1), "R = Reflect(Q, g_1)",
        "S = Reflect(Q, g_2)"]
inside = [mv("P", 0, 0.5), reload]
case("again", free, inside + [mv("P", 2, 0.5), run("SetCoords(P, 2, 0.5)"), mv("P", -2, 0.5)])
# the same without a new value
case("again", free, inside + [mv("P", 2, 0.5), run("UpdateConstruction()"), mv("P", -2, 0.5)])
case("again", free, inside + [mv("P", 2, 0.5), run('Rename(P, "W")'), mv("W", -2, 0.5)])

# an axis is no object of the document
case("axis", [num("n", 1), pt("O", 0, 0), "c = Circle(O, 1 n)", "g = Tangent(xAxis, c)", pt("Q", 2, 1),
              "R = Reflect(Q, g_1)", "S = Reflect(Q, g_2)"],
     [reload, redefine("c = Circle(O, 1.1 n)"), mv("O", 1, 1), setn("n", 1.5)])

cases.write()
