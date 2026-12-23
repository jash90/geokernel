"""Commands of lines of which no output is defined until something moves.

GeoGebra shows none of them up to then. The port lists the first one at once,
so these recordings are not searched for labels that GeoGebra does not have
(the ones of `lateoutputs` are).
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
for case in cases.cases:
    case["track_live_labels"] = True
cases.write()
