"""Commands of lines of which no output is defined until something moves.

Neither GeoGebra nor the port lists them up to then. A single line that is not
defined is listed here at once, so the replay lets such a line pass that
GeoGebra does not have (in `lateoutputs` it lets none pass).
"""

from caselib import Cases, mv, setn

cases = Cases("waitinggroups")


def run(line):
    return {"action": "run", "line": line}


undo = {"action": "undo"}
reload = {"action": "reload_ggb"}

INSIDE = ["A = (0, 0)", "P = (0.5, 0)", "c = Circle(A, 1)"]
TANGENT = run("t = Tangent(P, c)")
cases.case("tangent", INSIDE, [TANGENT, mv("P", 2, 0), reload])
# The point is on the circle first.
cases.case("tangent", INSIDE, [
    TANGENT, mv("P", 1, 0), mv("P", 2, 0), run("u = 1"), reload,
])
cases.case("tangent", INSIDE, [
    TANGENT, mv("P", 2, 0), mv("P", 0, 0), run("u = 1"), undo, mv("P", 2, 1), reload,
])
cases.case("tangent", INSIDE, [
    run("t_{5} = Tangent(P, c)"), mv("P", 2, 0), run("u = 1"), reload,
])
cases.case("tangent", INSIDE + ["t_{1} = 7"], [TANGENT, mv("P", 2, 0), run("u = 1"), reload])
cases.case("tangent", ["c: x^2 + 2y^2 = 4", "P = (0, 0)"], [
    TANGENT, mv("P", 3, 0), run("u = 1"), reload,
])

cases.case("lines", ["k = 1", "c: x^2 + k y^2 = 4"], [
    run("a = Asymptote(c)"), setn("k", -1), setn("k", 1), undo, reload,
])
cases.case("lines", ["A = (0, 0)", "B = (1, 0)", "C = (0, 2)", "D = (1, 3)", "g = Line(A, B)",
                     "h = Line(C, D)"], [
    mv("D", 0, 2), run("t = AngularBisector(g, h)"), mv("D", 1, 3), run("u = 1"), reload,
])
cases.case("lines", ["A = (0, 0)", "B = (2, 0)", "c = Circle(A, 1)", "g = Line(A, B)"], [
    mv("B", 0, 0), run("t = Tangent(g, c)"), mv("B", 1, 0), run("u = 1"), reload,
])
CIRCLE = ["k = 1", "c: x^2 + k y^2 = 4"]
cases.case("lines", CIRCLE, [run("d = Directrix(c)"), setn("k", 2), run("u = 1"), reload])
# A parabola has one directrix, one focus and one vertex.
PARABOLA = ["k = 0", "c: x^2 + k y^2 - y = 0"]
cases.case("lines", PARABOLA, [run("d = Directrix(c)"), setn("k", 2), run("u = 1"), reload])
cases.case("lines", PARABOLA, [
    run("d = Directrix(c)"), run('Rename(d, "e")'), setn("k", 2), run("u = 1"), reload,
])

# A circle in the other one leaves it: two tangents, then four.
NESTED = ["A = (0, 0)", "B = (0.5, 0)", "c = Circle(A, 3)", "d = Circle(B, 1)"]
COMMON = run("t = Tangent(c, d)")
cases.case("common", NESTED, [COMMON, mv("B", 3.5, 0), mv("B", 6, 0), run("u = 1"), reload])
cases.case("common", NESTED, [COMMON, mv("B", 6, 0), run("u = 1"), reload])
cases.case("common", NESTED, [
    COMMON, mv("B", 3.5, 0), run("u = 1"), run('Rename(t, "w1")'), undo, mv("B", 6, 0), undo,
    reload, mv("B", 6, 0),
])
# The circles touch from the inside first.
cases.case("common", NESTED, [COMMON, mv("B", 2, 0), mv("B", 3.5, 0), mv("B", 6, 0), reload])
# An outer one has another name when the inner ones appear.
for label in ("t", "t_{1}"):
    cases.case("common", NESTED, [
        COMMON, mv("B", 3.5, 0), run(f'Rename({label}, "w1")'), mv("B", 6, 0), reload,
    ])

# What a tangent reads gets a new definition: the label stays on its line.
READERS = [run("p = PerpendicularLine(A, t)"), run("q = Slope(t)")]
redo = {"action": "redo"}


def touching(x):
    return ["A = (0, 0)", f"P = ({x}, 0)", "c = Circle(A, 1)", "t = Tangent(P, c)"]


cases.case("changed", touching(1), [
    mv("P", 2, 0), *READERS, run("c = Circle(A, 1.5)"), undo, redo, reload,
])
cases.case("changed", touching(1), [mv("P", 2, 0), *READERS, run("c = Circle(A, 0.5)"), reload])
cases.case("changed", touching(1), [
    mv("P", 2, 0), *READERS, run("P = (0.5, 0)"), mv("P", 2, 0), reload,
])
INNER = ["A = (0, 0)", "B = (2, 0)", "c = Circle(A, 3)", "d = Circle(B, 1)"]
cases.case("changed", INNER, [
    COMMON, mv("B", 6, 0), *READERS, run("d = Circle(B, 0.5)"), undo, redo, reload,
])
cases.case("changed", INNER, [COMMON, mv("B", 6, 0), *READERS, run("c = Circle(A, 3.5)"), reload])
# The other bisector appears through the new definition: the first one stays
# on its line, the name goes to the other one or is free.
ANGLE = ["O = (0, 0)", "C = (0, 2)", "P = (1, 2)", "c = Line(O, (1, 0))", "h = Line(C, P)"]
ONE = [
    mv("P", 0, 2), run("t = AngularBisector(c, h)"), mv("P", 1, 2),
    run("p = PerpendicularLine(O, t)"), run("q = Slope(t)"),
]
TURN = run("c = Line(O, (3, 1))")
cases.case("changed", ANGLE, [*ONE, TURN, undo, redo, reload])
cases.case("changed", ANGLE, [*ONE, run('Rename(t, "s")'), TURN, undo, redo, reload])
# An undo reads the file again, which does not have the name.
cases.case("changed", ANGLE, [*ONE, run("u = 1"), undo, TURN, reload])
# The circles get two more tangents.
cases.case("changed", NESTED, [
    COMMON, mv("B", 3.5, 0), *READERS, run("c = Circle(A, 2)"), undo, redo, reload,
])
cases.case("changed", NESTED, [COMMON, mv("B", 6, 0), *READERS, run("c = Circle(A, 3.5)"), reload])
cases.case("changed", INSIDE, [
    TANGENT, mv("P", 2, 0), *READERS, run("c = Circle(A, 1.5)"), undo, redo, reload,
])
# None is defined yet.
cases.case("changed", touching(1), [run("c = Circle(A, 1.5)"), *READERS, mv("P", 3, 0), reload])
cases.case("changed", INSIDE, [TANGENT, run("c = Circle(A, 0.2)"), mv("P", 2, 0), reload])
cases.case("changed", INSIDE, [TANGENT, run("P = (2, 0)"), reload])

# The name of the command gets a definition with several lines: the first line
# takes it with its readers, the others get names of their own.
AGAIN = [run("r = Slope(t)"), run("u = 1"), undo, reload]
READ_LINE = INSIDE + ["t = Line(A, P)", "q = Slope(t)"]
cases.case("changed", READ_LINE, [mv("P", 2, 0), TANGENT, *AGAIN, mv("P", 5.5, 0)])
cases.case("changed", NESTED + ["t = Line(A, B)", "q = Slope(t)"], [mv("B", 6, 0), COMMON, *AGAIN])
cases.case("changed", ["A = (0, 0)", "P = (0, 0)", "G = (1, 1)", "g = Line(A, G)"], [
    run("h = Line(A, P)"), run("t = Line(G, (3, 0))"), run("q = Slope(t)"),
    mv("P", 2, 0), run("t = AngularBisector(g, h)"), *AGAIN,
])
cases.case("changed", READ_LINE, [
    TANGENT, run("r = Slope(t)"), mv("P", 2, 0), run("u = 1"), undo, reload,
])
cases.case("changed", INSIDE, [
    TANGENT, mv("P", 2, 0), run("r = Slope(t)"), run("t = Tangent(P, Circle(A, 1.2))"), reload,
])
# The same definition again changes nothing. The harness stores no undo step
# for it, the desktop program does: an undo needs another edit before it.
cases.case("changed", INSIDE, [
    TANGENT, mv("P", 2, 0), *READERS, run("s = Slope(t_{1})"), TANGENT, run("u = 1"), undo, reload,
])
cases.case("changed", INSIDE, [
    TANGENT, mv("P", 2, 0), run("q = Slope(t_{1})"), run("r = Slope(t)"),
    run("t_{1} = Tangent(P, c)"), run("u = 1"), undo, reload,
])
# Nothing reads the old line, so the command labels its lines itself: the last
# one that waits for the name keeps it. A line that is defined has it alone.
FREE = "t = Line(A, P)"
cases.case("changed", INSIDE + [FREE], [TANGENT, mv("P", 2, 0), *AGAIN])
cases.case("changed", touching(1)[:3] + [FREE], [
    mv("P", 0.5, 0), TANGENT, mv("P", 2, 0), *AGAIN,
])
cases.case("changed", INSIDE + [FREE], [mv("P", 1, 0), TANGENT, mv("P", 2, 0), *AGAIN])
# The second line of Directrix takes the name from the first in any case.
cases.case("changed", PARABOLA + ["t = Line((0, 0), (1, 1))", "q = Slope(t)"], [
    run("t = Directrix(c)"), setn("k", 2), *AGAIN,
])
# Another definition of one line removes the other lines with their readers, in
# either spelling of a name, also when it reads a point that was made later.
READ = ["A = (0, 0)", "P = (2, 0)", "c = Circle(A, 1)", "t = Tangent(P, c)",
        "q = Slope(t_1)", "r = Slope(t_2)"]
for line in ("t_1 = Tangent(Z, c)", "t_2 = Tangent(Z, c)", "t_1 = Line(Z, A)"):
    cases.case("changed", READ + ["Z = (0, 2)"], [run(line), undo, redo, reload])
cases.case("changed", ["Z = (0, 2)", *READ], [run("t_1 = Line(Z, A)"), undo, redo, reload])
cases.case("changed", ["A = (0, 0)", "B = (6, 0)", "Z = (0, 5)", "c = Circle(A, 3)", "d = Circle(B, 1)",
                       "t = Tangent(c, d)", "q = Slope(t_1)", "r = Slope(t_2)", "s = Slope(t_4)"], [
    run("t_1 = Tangent(Z, c)"), undo, redo, reload,
])

# The command has no name.
cases.case("bare", INSIDE, [run("Tangent(P, c)"), mv("P", 2, 0), run("q = Slope(f)")])
cases.case("bare", NESTED, [run("Tangent(c, d)"), mv("B", 3.5, 0), run("q = Slope(f)")])
cases.case("bare", CIRCLE, [run("Directrix(c)"), setn("k", 2), run("u = 1"), reload])
cases.case("bare", CIRCLE, [run("Asymptote(c)"), setn("k", -1), run("u = 1"), reload])
for command in ("Directrix(c)", "Focus(c)", "Vertex(c)"):
    cases.case("bare", PARABOLA, [run(command), setn("k", 2), run("u = 1"), reload])
for command in ("Focus(c)", "Vertex(c)"):
    cases.case("bare", PARABOLA, [run(command), run("u = 1"), undo, setn("k", 2), reload])
# The point is on the circle or the conic first.
for conic in ("c = Circle(A, 1)", "c: x^2 + 2 y^2 = 1"):
    lines = ["A = (0, 0)", "P = (1, 0)", conic]
    cases.case("bare", lines, [run("Tangent(P, c)"), mv("P", 2, 0), run("q = Slope(f)"), reload])

# Two names for four lines.
cases.case("short", ["A = (0, 0)", "B = (3.5, 0)", "c = Circle(A, 3)", "d = Circle(B, 1)"], [
    run("{a, b} = Tangent(c, d)"), mv("B", 6, 0), reload,
])

# Such a command is the new definition of an object. What reads the object
# reads the first line then, and the others get the next default names. If
# nothing reads it, the names are those of a new command.
LINE = run("t = Line(A, B)")
SLOPE = run("q = Slope(t)")
SLOPES = [run("q = Slope(t_{1})"), run("r = Slope(t_{2})")]
TWO = ["A = (0, 0)", "B = (3, 1)", "P = (0.5, 0)", "Q = (0, 3)", "c = Circle(A, 1)"]
OUT = mv("P", 2, 0)
PAIR = [OUT, TANGENT]


def redefined(script, *steps):
    cases.case("redefined", script, [*steps, undo, redo, reload])


redefined(TWO, LINE, SLOPE, TANGENT, OUT)
redefined(TWO, LINE, TANGENT, OUT)
redefined(TWO, LINE, run("f = Line(B, Q)"), SLOPE, OUT, TANGENT)
redefined(TWO + ["t_1 = 5"], LINE, OUT, TANGENT)
cases.case("redefined", TWO, [LINE, TANGENT, reload, OUT, reload])
cases.case("redefined", TWO, [
    LINE, SLOPE, OUT, TANGENT, run('Rename(t, "s")'), run("c = Circle(A, 1.5)"), reload,
])
BISECTOR = ["M = (1, 0)", "C = (0, 2)", "N = (1, 2)", "g = Line(A, M)", "h = Line(C, N)"]
redefined(TWO + BISECTOR, run("t = AngularBisector(g, h)"), SLOPE, OUT, TANGENT)
# Two circles, first without the inner tangents.
FAR = ["A = (0, 0)", "B = (3, 1)", "D = (3.5, 0)", "c = Circle(A, 3)", "d = Circle(D, 1)"]
APART = mv("D", 6, 0)
redefined(FAR, LINE, SLOPE, COMMON, APART)
redefined(FAR, LINE, COMMON, APART)
redefined(FAR, LINE, APART, COMMON)
# Directrices, the last ones of a parabola.
CONIC = ["A = (0, 0)", "B = (3, 1)", "k = 1", "e: x^2 + k y^2 = 4"]
DIRECTRIX = run("t = Directrix(e)")
redefined(CONIC, LINE, SLOPE, setn("k", 2), DIRECTRIX)
redefined(CONIC, LINE, SLOPE, DIRECTRIX, setn("k", 2))
redefined(["A = (0, 0)", "B = (3, 1)", "k = 0", "e: y^2 + k x^2 = 4 x"],
          LINE, SLOPE, DIRECTRIX, setn("k", 0.5))
# Points.
POINT = run("V = (1, 2)")
READER = run("W = V + (1, 1)")
redefined(CONIC, POINT, READER, setn("k", 2), run("V = Focus(e)"))
for reader in ([READER], []):
    redefined(CONIC, POINT, *reader, setn("k", -1), run("V = Vertex(e)"), setn("k", 2))
# The object is an output of another command, whose other outputs go.
for name in ("t_{1}", "t_{2}"):
    redefined(TWO, *PAIR, *SLOPES, run(f"{name} = Tangent(Q, c)"))
redefined(TWO, TANGENT, OUT, SLOPE, run("t = Tangent(Q, c)"))
redefined(TWO, *PAIR, SLOPES[1], run("t_{1} = Tangent(Q, c)"))
redefined(TWO, *PAIR, SLOPES[0], run("f = PerpendicularLine(A, t_{2})"), run("t_{1} = Tangent(Q, c)"))
IN = [line.replace("Q = (0, 3)", "Q = (0, 0.5)") for line in TWO]
redefined(IN, *PAIR, run("t_{1} = Tangent(Q, c)"), mv("Q", 0, 3))
redefined(IN, *PAIR, SLOPES[1], run("t_{2} = Tangent(Q, c)"), mv("Q", 0, 3))
# The command stays when only constants change.
HIGH = run("t = Tangent((0, 3), c)")
HIGHER = run("t_{1} = Tangent((0, 4), c)")
redefined(TWO, HIGH, *SLOPES, HIGHER)
redefined(TWO, HIGH, SLOPES[1], HIGHER)
redefined(TWO, run("t = Tangent((0, 1), c)"), SLOPE, HIGH)
redefined(TWO, run("t = Tangent(Q, x^2 + y^2 = 1)"), *SLOPES, run("t_{1} = Tangent(Q, x^2 + y^2 = 2)"))
redefined(TWO, HIGH, *SLOPES, run("t_{1} = Tangent(Q, c)"))
redefined(TWO, run("t = Tangent(Q, c)"), *SLOPES, HIGHER)
# The same definition again changes nothing.
MOVING = "Tangent((x(B), 5), c)"
for script, steps, line in (
    (TWO, [*PAIR, *SLOPES], "t_{1} = Tangent(P, c)"),
    (TWO, [TANGENT, OUT, SLOPES[0], SLOPE], "t = Tangent(P, c)"),
    (TWO, [run(f"t = {MOVING}"), *SLOPES], f"t_{{1}} = {MOVING}"),
    (CONIC, [DIRECTRIX, setn("k", 2), SLOPES[0]], "t = Directrix(e)"),
):
    cases.case("redefined", script, [*steps, run(line), reload])
# The sides of a polygon read it.
for polygon in ("Polygon(A, B, Q)", "Polygon(A, B, 4)"):
    for steps in ([OUT, TANGENT], [TANGENT, OUT]):
        redefined(TWO, run(f"t = {polygon}"), *steps)
# A default name as the name of the object.
redefined(FAR, run("f = Line(A, B)"), run("q = Slope(f)"), APART, run("f = Tangent(c, d)"))
# The inputs of `Tangent` in the other order are the same definition.
cases.case("redefined", TWO, [
    run(f"t = {MOVING}"), *SLOPES, run("t_{1} = Tangent(c, (x(B), 5))"), reload])
# Of two lines in opposite directions only the second bisector is there.
redefined(["A = (0, 0)", "B = (1, 1)"], LINE, SLOPE, run("t = AngularBisector(y = 0, -y = 1)"))
# One input is written as before, but it is no constant, and the other is new.
for old, new in (
    ("(x(B), 5), x^2 + y^2 = 1", "(x(B), 5), x^2 + y^2 = 2"),
    ("(x(B), 2), Circle((0, 0), 1)", "(x(B), 2), Circle((0, 0), 2)"),
    ("(0, 5), Circle((0, 0), sqrt(y(B) + 1))", "(3, 5), Circle((0, 0), sqrt(y(B) + 1))"),
):
    redefined(["B = (3, 1)"], run(f"t = Tangent({old})"), *SLOPES, run(f"t_{{1}} = Tangent({new})"))
# The same for a number inside a written input. A plus sign before it changes nothing.
NUMBERS = ["A = (0, 0)", "f(x) = x^2", "g: y = 1"]
CIRCLE, BISECTOR = "Tangent((3, 1), Circle(A, %s))", "AngularBisector(Tangent(%s, f), g)"
for command in (CIRCLE, BISECTOR):
    cases.case("redefined", NUMBERS, [
        run("t = " + command % "1"), *SLOPES, run("t_{1} = " + command % "+1"), reload])
for command in (BISECTOR, "Tangent(Vertex(Polygon((3, 0), (0, 3), A), %s), Circle(A, 1))"):
    redefined(NUMBERS, run("t = " + command % "1"), *SLOPES, run("t_{1} = " + command % "2"))
# The order of the two lines is fixed one step after the step that defines both. An undo and a redo keep it.
SLOPE_PAIR = [run("q = Slope(t_{1})"), run("r = Slope(t)")]
FIRST, SECOND = [mv("P", 6, 1), mv("P", 1.5, 0.5)], [mv("P", 1, 0), mv("P", 0, 2)]
for between in ([], [undo, redo], [run("v = 2"), undo]):
    cases.case("order", INSIDE, [
        TANGENT, *FIRST, *between, *SECOND, *SLOPE_PAIR, run("u = 1"), undo, reload])
AROUND = [mv("P", x, y) for x, y in (
    (1.2, 0.3), (1.1, 0.6), (0.9, 0.9), (0.6, 1.1), (0.3, 1.2), (0, 1.3))]
cases.case("order", INSIDE, [
    TANGENT, mv("P", 0.8, 0), mv("P", 0.95, 0.05), mv("P", 1.1, 0.1), *AROUND, *SLOPE_PAIR,
    run("u = 1"), undo, undo, redo, reload])
cases.case("order", ["A = (0, 0)", "P = (1.2, 0)", "c = Circle(A, 1)"], [
    TANGENT, run("q = Slope(t_{1})"), *AROUND, mv("P", -0.6, 1.1), mv("P", -1.2, 0.1),
    run("u = 1"), undo, undo, redo, reload])
# An undo, a redo and a file forget the names that outputs wait for. A definition
# after that gives its outputs their names all the same.
WAITING = ["A = (0, 0)", "P = (3, 0)", "Q = (1, 0)", "J = (0.5, 0)", "R = (0, 3)", "k = 1",
           "c = Circle(A, 1)", "h: x^2 - y^2 = 1"]
THREE = ["A = (0, 0)", "B = (1.5, 0)", "C = (5, 0)", "c = Circle(A, 1)", "d = Circle(B, 1)",
         "e = Circle(C, 1)", "h: x^2 - y^2 = 1"]
VERTEX = run("s = Vertex(h)")
WAYS = ([], [undo, redo], [reload])


def reopened(script, before, *after, ways=WAYS):
    for way in ways:
        cases.case("reopened", script, [
            *before, *way, *after, run("u = 1"), undo, redo, reload])


for read in ([], [run("q = Slope(t_{1})")]):
    reopened(WAITING, [VERTEX, TANGENT, *read], run("t_{1} = Tangent(R, c)"))
    # Open: the port names the unread second line at the drag, not at the undo after it.
    reopened(WAITING, [VERTEX, TANGENT, *read], run("t_{1} = Tangent(Q, c)"), mv("Q", 0, 2),
             ways=WAYS if read else WAYS[:1])
    reopened(WAITING, [VERTEX, TANGENT, *read], run("t_{1} = Tangent(J, c)"), mv("J", 3, 1))
reopened(WAITING, [VERTEX, TANGENT], run("t_{1} = Vertex(x^2 + 4 y^2 = 4)"))
reopened(WAITING, [VERTEX, TANGENT], run("t_{1} = Vertex(x^2 - k y^2 = 1)"), setn("k", -2))
reopened(THREE, [VERTEX, run("t = Tangent(c, e)")], run("t_{1} = Tangent(c, d)"), undo, redo, mv("B", 5, 1))
CROSSED = ["A = (0, 0)", "P = (0.5, 0)", "c = Circle(A, 1)", "d = Circle(A, 2)",
           "e: x^2 / 9 + y^2 / 4 = 1", "l: x = 0", "m: y = x"]
for read in ([], [run("q = Distance(P, d)")]):
    reopened(CROSSED, [TANGENT], run("AngularBisector(l, m)"), *read, run("d = Directrix(e)"))
# The name in the definition is one that an output waits for.
reopened(["k = 2", "c: x^2 + k y^2 = 4", "d: x^2 + k y^2 = 9"], [run("Asymptote(c)")],
         run("f = Asymptote(d)"), setn("k", -4), ways=WAYS[1:])
reopened(["A = (0, 0)", "k = 0", "c: x^2 + k y^2 + y = 4", "d: x^2 + k y^2 + y = 9"],
         [run("t = Directrix(c)"), run("r = Midpoint(A, Intersect(t, yAxis))")],
         run("t = Directrix(d)"), setn("k", 2))
reopened(["A = (0, 0)", "P = (0, 3)", "J = (0.5, 0)", "c = Circle(A, 1)"], [run("t = Tangent(P, c)")],
         run("t = Tangent(J, c)"), mv("J", 0, 2))
# `t` that names no object is the variable of a function.
cases.case("order", ["A = (0, 0)", "P = (1.2, 0)", "c = Circle(A, 1)"], [
    TANGENT, run("q = Slope(t)"), *AROUND, mv("P", -0.6, 1.1), mv("P", -1.2, 0.1),
    run("u = 1"), undo, undo, redo, reload])
for case in cases.cases:
    case["track_live_labels"] = True
cases.write()
