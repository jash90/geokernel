#!/usr/bin/env python3
"""Writes cases/locusdriver.json: the moving point after its locus is made.

The constructor of a locus ends with `path.pointChanged(P)`: the moving point
takes the parameter of its own place anew. Where the way from the parameter to
the place and back does not close (near the open ends of a hyperbola, on an
implicit curve, on another locus) the point jumps, and what depends on it stays
where it was until something recalculates it.

New cases go at the end of their topic and new topics at the end of the file,
so that existing ids keep their meaning.
"""

from caselib import Cases, mv, num, pt, setn

cases = Cases("locusdriver")
case = cases.case


def run(line):
    return {"action": "run", "line": line}


IMAGE = ["u = x(P)", "X = (x(P) + 1, y(P))"]
TWO_LOCI = [run("L = Locus(X, P)"), run("M = Locus(X, P)")]


def moved(path, parameter):
    """Two loci of one moving point, then the path itself moves."""
    return path + [f"P = Point(f, {parameter})"] + IMAGE, TWO_LOCI + [mv("A", 0.5, 1.25)]


HYPERBOLA = [pt("A", 1, 1), pt("B", 4, 2), "f = Hyperbola(A, B, 1)"]
IMPLICIT = [pt("A", 1, 1), "f: x^3 + y^3 - 3 x y = x(A) - 1"]
LOCUS = [pt("A", 1, 1), pt("B", 4, 2), "c = Circle(A, 2)", "E = Point(c)", "F = Midpoint(E, B)",
         "f = Locus(F, E)"]

# ------------------------------------------- the point is far out on its branch
case("hyperbola", *moved(HYPERBOLA, "0.0004"))
case("hyperbola", *moved(HYPERBOLA, "0.9996"))
# the locus is made while the point stands there, and the tangent reads the point
case("hyperbola", [pt("F", -1, 0), pt("G", 3, 2), "h = Hyperbola(F, G, 1)",
                   "P = Point(h, 0.00036)", "g = Tangent(P, h)", pt("Q", 1, 3),
                   "R = Reflect(Q, g)", "L = Locus(R, P)"], [mv("Q", 2, 1)])

# ------------------------------------------------ curves made of drawn points
case("implicit", *moved(IMPLICIT, "0.3"))
case("implicit", *moved(IMPLICIT, "1"))
case("locus", *moved(LOCUS, "0"))
case("locus", *moved(LOCUS, "0.0004"))

# ----------------------------------------------- the point is at infinity, or undefined
case("infinite", [pt("A", 1, 1), pt("B", 4, 2), "f = Line(A, B)", "P = Point(f, 0)"] + IMAGE,
     TWO_LOCI + [mv("A", 0.5, 1.25)])
case("undefined", [pt("A", 1, 1), num("t", 0.3), "c: x^3 + y^3 - 3 x y = x(A) - 1",
                   "P = Point(c, sqrt(t))"] + IMAGE,
     [setn("t", -1), run("L = Locus(X, P)"), setn("t", 0.5), run("M = Locus(X, P)"),
      mv("A", 0.5, 1.25)])

# --------------- the place stays, but the point now belongs to another side of the polygon
SQUARE = [pt("A", 0, 0), pt("B", 2, 0), pt("C", 2, 2), pt("D", 0, 2), "q = Polygon(A, B, C, D)",
          "P = Point(q)", "X = (x(P) + 1, y(P))"]
case("side", SQUARE, [run("SetValue(P, (1, 2))"), run("SetValue(A, (0, 4))"),
                      run("L = Locus(X, P)"), run("SetValue(A, (0, 6))")])

# --------------------------------------- reading a document puts the point at its parameter
undo, redo, reload_ggb = ({"action": name} for name in ("undo", "redo", "reload_ggb"))
make = run("L = Locus(X, P)")


def delete(label):
    return {"action": "delete", "label": label}


def redefine(label, definition):
    return {"action": "redefine", "line": f"{label} = {definition}"}


OTHERS = [pt("Z", 5, 5), pt("W", 6, 5)]
for path, parameter in ((HYPERBOLA, "0.0004"), (IMPLICIT, "0.3")):
    script = path + [f"P = Point(f, {parameter})"] + IMAGE + OTHERS
    case("reopened", script, [make, reload_ggb, delete("Z"), run("M = Locus(X, P)")])
    case("undone", script, [make, undo, redo, delete("Z"), run("M = Locus(X, P)")])
    # any other deletion leaves the point where the locus put it, also its own
    case("deleted", script, [make, delete("Z"), delete("L"), delete("W")])
    case("retyped", script, [make, make, delete("Z"), mv("A", 0.5, 1.25)])
    case("renamed", script, [make, run('Rename(P, "Q")'), run('Rename(X, "R")'), delete("Z")])
    # a new definition reads the document, new coordinates of a free point do not
    case("redefined", script, [make, redefine("Z", "(6, 6)"), redefine("Z", "A + (1, 2)"), delete("W")])
    case("redefined", script, [make, redefine("X", "(x(P) + 2, y(P))"), delete("Z")])
    # what is made after the locus reads the new place, until the point is computed again
    case("reader", script, [make, run("G = (x(P), 1)"), delete("Z"), delete("L"), delete("W")])
    case("computed", script, [make, run("G = (x(P), 1)"), mv("A", 0.5, 1.25), delete("Z")])
    case("computed", script, [make, run("G = (x(P), 1)"), run("UpdateConstruction()"), delete("Z")])
    case("renamedabove", script, [make, run('Rename(A, "Q")'), delete("Z")])
    case("renamedbeside", script, [make, run('Rename(W, "Q")'), run('Rename(L, "K")')])
    # The file holds what was computed from the moved point.
    reader = run("G = (x(P), 1)")
    case("saved", script, [make, reader, reload_ggb])
    case("saved", script, [make, reader, mv("A", 0.5, 1.25), reload_ggb])
    case("saved", script, [make, run('Rename(P, "Q")'), reload_ggb])
    # The second locus finds the point at its parameter, as the first one did.
    case("saved", script, [make, reload_ggb, run("M = Locus(X, P)"), reader, reload_ggb])
    case("saved", script, [make, mv("A", 0.5, 1.25), redefine("X", "(x(P) + 2, y(P))"), delete("Z")])
    # The point that an older locus draws reads the moved point, which that locus does not follow.
    older = ["k = 1", pt("J", 0, 0), "j = Circle(J, 1)", "S = Point(j)", "R = S + (x(P), k)",
             "O = Locus(R, S)"]
    for reading in ([reload_ggb], [run("UpdateConstruction()")], [undo, redo]):
        case("older", script + older, [make, setn("k", 2)] + reading + [delete("Z")])
    case("older", script + older + ["T = Point(O, 0.25)"], [make, setn("k", 2), reload_ggb, delete("Z")])
    case("older", script + older, [make, setn("k", 2), redefine("R", "S + (x(P), k + 1)"), delete("Z")])
    # The cascade of a renamed object reads the point where it is.
    for old in ("k", "S", "J"):
        case("older", script + older, [make, run(f'Rename({old}, "V")'), delete("Z")])
    # The saved file still shows the point where the deleted locus put it.
    case("older", script + older, [make, setn("k", 2), delete("L"), reload_ggb, delete("Z")])
    # A number becomes a locus of that kind.
    case("older", script + older[:-1] + ["N = 3"], [make, redefine("N", "Locus(R, S)"), delete("Z")])
    # What is made or updated when the locus is gone reads the place where it left the point.
    case("reader", script, [make, delete("L"), run("M = {P, A}"), delete("Z"), delete("W")])
    for reader in ("O: (x - x(P))^2 + 2 (y - y(P))^2 = k", 'O = "a" + (x(P) + k)', "O: x^3 + y^3 = x(P) + k",
                   "O = Midpoint(Midpoint(P, (k, 0)), J)", "O = Midpoint((k, 0), Midpoint(P, J))"):
        case("updated", script + ["k = 1", pt("J", 0, 0), reader],
             [make, delete("Z"), delete("L"), setn("k", 2), delete("W")])
    # The point gets another path when nothing reads it.
    lone = path + ["d = Circle(A, 1)", f"P = Point(f, {parameter})", "X = (x(P) + 1, y(P))"] + OTHERS
    case("redefined", lone, [make, delete("X"), redefine("P", "Point(d, 0.3)"), delete("Z"), delete("W")])

# ------------ what stands above the moving point is computed again, and the point with it
def driver(path, parameter):
    return path + [f"P = Point(f, {parameter})"] + IMAGE + OTHERS


CIRCLE = [pt("A", 1, 1), "f = Circle(A, 2)"]
for path, parameter, definitions in (
        (HYPERBOLA, "0.0004", ("Hyperbola(A, B, 0.75)", "Hyperbola(A, B, 1)")),
        (CIRCLE, "0.45", ("Circle(A, 3)", "Circle(A, 2)"))):
    for definition in definitions:
        case("constants", driver(path, parameter), [make, redefine("f", definition), delete("Z")])
HALVED = [pt("A", 1, 1), pt("B", 4, 2), "a = 2", "r = a / 2", "f = Hyperbola(A, B, r)"]
for definition in ("a / 2.5", "a / 2"):
    case("constants", driver(HALVED, "0.0004"), [make, redefine("r", definition), delete("Z")])
for definition in ("(0.5, 1.25)", "(1, 1)"):
    case("constants", driver(HYPERBOLA, "0.0004"), [make, redefine("A", definition), delete("Z")])

# ------------------------- a value between the change and the moving point stays the same
for source, radius, changes in (
        ("a = 2", "floor(a) / 2", (setn("a", 2.5), setn("a", 2))),
        ("b = true", "If(b, 1, 1)", (run("SetValue(b, false)"), run("SetValue(b, true)"))),
        (pt("Q", 2, 0), "floor(x(Q)) / 2", (mv("Q", 2.5, 1), run("SetCoords(Q, 2, 0)")))):
    path = [pt("A", 1, 1), pt("B", 4, 2), source, f"r = {radius}", "f = Hyperbola(A, B, r)"]
    for change in changes:
        case("absorbed", driver(path, "0.0004"), [make, change, delete("Z")])

# ---------------------------------------- several loci move the point one after the other
for path, parameter in ((HYPERBOLA, "0.0004"), (IMPLICIT, "0.3"), (LOCUS, "0.0004")):
    script = driver(path, parameter)
    again = run("M = Locus(X, P)")
    case("several", script, [make, again, reload_ggb, delete("Z")])
    case("several", script, [make, again, run("N = Locus(X, P)"), delete("L"), reload_ggb, delete("Z")])
    # What is computed between the two loci stays at the place that the point had then.
    for between in ([], [run("UpdateConstruction()")], [reload_ggb], [undo, redo]):
        case("several", script, [make, run("G = (x(P), 1)")] + between + [again, delete("Z"), delete("L")])

# --------------------------------------------------------------- the same definition again
script = driver(HYPERBOLA, "0.0004")
case("retyped", script, [make, redefine("P", "Point(f, 0.0004)"), delete("Z")])
case("retyped", script, [make, redefine("X", "(x(P) + 1, y(P))"), delete("Z")])
case("retyped", script, [make, mv("A", 0.5, 1.25), make, delete("Z")])

# ----------- a new definition of an object that others read reads the whole document again
other = redefine("U", "W + (1, 2)")
for before in ([make], [make, mv("A", 0.5, 1.25)], [make, delete("L")]):
    case("reread", script + [pt("U", 1, 0), "V = U + (1, 1)"], before + [other, delete("Z")])
case("reread", script + ["K = Circle(Z, 1)", "Q = Point(K, 0.3)"],
     [redefine("K", "Locus(X, P)"), delete("Z"), delete("W")])
cases.write()
