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

# ------------------- everything keeps the place at which it read the moving point last
update = run("UpdateConstruction()")
FAR = ["Q = Point(f, 0.9996)", "V = (x(Q) + 1, y(Q))"]
again, other = run("M = Locus(X, P)"), run("N = Locus(V, Q)")
for path in (HYPERBOLA, LOCUS):
    script = driver(path, "0.0004")
    # The value of a function or of a list does not tell where it read the point.
    for reader in (["g(x) = x(P) x", "Y = (g(1), 0)"],
                   ["g = Curve(x(P) t, y(P) t, t, 0, 1)", "Y = g(1)"],
                   ["g(x) = If(x > 0, x(P) x)", "Y = (g(1), 0)"],
                   ["g: y > x(P) x"], ["g = Polynomial({(0, 0), (1, x(P)), (2, 1)})", "Y = (g(1), 0)"]):
        made = [run(line) for line in reader]
        case("functions", script, [make] + made + [update, delete("Z")])
        case("functions", script, [make] + made + [undo, redo, delete("Z")])
        case("functions", script, [make] + made + [again, delete("Z")])
        case("functions", script + reader, [make, delete("Z"), reload_ggb, delete("W")])
    for member, reader in (("Circle(P, 1)", "Center(Element(l, 1))"), ("Line(P, A)", "Slope(Element(l, 1))"),
                           ("Segment(P, A)", "Length(Element(l, 1))"), ("Vector(P)", "Length(Element(l, 1))"),
                           ("P", "Element(l, 1)")):
        reader = [f"l = {{{member}}}", f"H = {reader}"]
        if member not in ("Segment(P, A)", "P"):
            case("elements", script + reader, [make, delete("Z"), delete("W")])
        case("elements", script, [make] + [run(line) for line in reader] + [again, delete("Z")])
    # Two moving points: each has places of its own.
    script = driver(path, "0.0004") + FAR
    both = run("Y = (x(P), x(Q))")
    for between in ([update], [undo, redo], [run("SetCoords(A, 1, 1)")], []):
        case("two", script, [other, both] + between + [make, delete("Z"), delete("N"), delete("W")])
    case("two", script, [make, both, other, run("G = (x(P), x(Q))"), again, delete("Z"), delete("M")])
    # A free point on a path that follows the moving point.
    for free in ("Point(d)", "PointIn(d)"):
        free = [run("d = Circle(P, 1)"), run(f"H = {free}")]
        for before in ([make, update], [make], [make, undo, redo]):
            case("free", driver(path, "0.0004"), before + free + [delete("Z")])
            if path is HYPERBOLA or before == [make]:
                case("free", driver(path, "0.0004"), before + free + [delete("Z"), undo])
        if path is LOCUS:
            case("free", driver(path, "0.0004"), [make, update] + free + [reload_ggb, delete("Z")])
        case("free", driver(path, "0.0004"), [make, update] + free + [run("SetCoords(H, 2, 2)"), delete("Z")])

# An output that is not defined has no name. Only one of the two places of P is in the circle.
script = driver(LOCUS, "0.0004") + [pt("K", 3.5, 2.5), "o = Circle(K, 2.405)"]
for reader in ("g = Tangent(P, o)", "g = Intersect(Segment(P, (1, 0.1)), o)", "Tangent(o, Circle(P, 0.001))"):
    case("unnamed", script, [run(reader), make, delete("Z"), reload_ggb, delete("W")])
    case("unnamed", script, [make, run(reader), delete("Z"), update, delete("W")])
# Outputs whose number at the moved place is not the number at the place of the parameter.
for path, given, reader in ((LOCUS, script[-2:], "r = Tangent(P, o)"),
                            (HYPERBOLA, [pt("J", 0, 0), "o = Circle(J, 1)"], "r = Intersect(Line(P, J), o)")):
    made = [make, delete("L"), run(reader), delete("Z"), run('Rename(W, "Y")')]
    for after in ([update, delete("Y")], [undo, redo], [reload_ggb]):
        case("unnamed", driver(path, "0.0004") + given, made + after)
one_name = run("s = Intersect(Line(P, P + (y(P) - 2.5, 3.5 - x(P))), o)")
case("unnamed", driver(LOCUS, "0.0004") + script[-2:],
     [make, delete("L"), one_name, delete("Z"), run('Rename(W, "Y")'), update, delete("Y")])

# ------------------------------------------- the path is itself a locus and its point is set
for command in ("SetCoords(E, 1, 3)", "SetValue(E, (1, 3))"):
    case("sampled", driver(LOCUS, "0.0004"), [make, run(command), delete("Z")])

# ----------------------------------------------------- the path is a list of segments
for closed in ("", ", Segment(J, A)"):
    listed = [pt("A", 1, 1), pt("B", 4, 2), pt("J", 0, 0), pt("Z", 5, 5), pt("W", 6, 5),
              f"l = {{Segment(A, B), Segment(B, J){closed}}}", "P = Point(l, 0.3)", "X = (x(P) + 1, 2)"]
    for after in ([update], [undo, redo], [reload_ggb], [run("SetCoords(A, 1, 1)")], [mv("A", 0.5, 1.25)],
                  [run("H = (x(P), 1)"), delete("Z"), update]):
        case("listed", listed, [make] + after + [delete("W")])

# --------------- an object that nothing but its own sides reads becomes another kind,
# and a free object that is read takes the constants of another one
for path in (HYPERBOLA, LOCUS):
    script = driver(path, "0.0004") + [pt("J", 0, 0)]
    for definition in ("3", "(1, 3)", "Midpoint(A, B) + (1, 1)", "Circle(J, B)"):
        case("replaced", script + ["r = Polygon(J, B, A)"], [make, redefine("r", definition)])
    for before, after, reader in (
            ("r = {1, 2}", "r = {1, 3}", "q = r + 1"), ("r = {J, 2}", "r = {J, 3}", "q = Length(r)"),
            ('r = "a"', 'r = "b"', 'q = r + "c"'), ('r = "a" + x(J)', 'r = "b" + x(J)', 'q = r + "c"'),
            ("r(x) = x + 1", "r(x) = x + 2", "q = r(1)"),
            ("r(x) = x + x(J)", "r(x) = x + x(J) + 1", "q = r(1)"),
            ("r(x, y) = x + y", "r(x, y) = x + 2y", "q = r(1, 2)"),
            ("r = Sequence(i, i, 1, 3)", "r = Sequence(i, i, 1, 4)", "q = Sum(r)")):
        case("replaced", script + [before, reader], [make, {"action": "redefine", "line": after}])
    for before, after, reader in (("r: x^2 + y^2 = 2", "r: x^2 + y^2 = 3", "q = Radius(r)"),
                                  ("r: y > x", "r: y > 2x", "q = r(1, 2)"),
                                  ("r: x^3 + y^3 = 2", "r: x^3 + y^3 = 3", "q = Reflect(r, xAxis)")):
        case("replaced", script + [before, reader], [make, run(after)])

# --------------- what depends on the places that the moving point has had before
for given in (["q = Circle(A, 0.5)", "r = Tangent(P, q)"], ["r = Hyperbola(A, X, 1)", "R = Point(r, 0.0004)"]):
    script = driver(LOCUS, "0.0004") + given
    for after in ([], [undo, redo], [reload_ggb]):
        # The port writes a file with L before the redefined X that only L reads.
        if given[1][0] != "r" or after != [reload_ggb]:
            case("history", script, [make, redefine("X", "(x(P) + 2, y(P))"), delete("Z")] + after + [delete("L")])
        case("history", script, [make, delete("Z")] + after + [delete("L")])

# A list may read the point itself rather than a value computed from it.
for path in (HYPERBOLA, LOCUS):
    script = driver(path, "0.0004")
    for member, reader in (("Segment(P, A)", "Length(Element(l, 1))"), ("P", "Element(l, 1)")):
        case("members", script + [f"l = {{{member}}}", f"H = {reader}"], [make, delete("Z"), delete("W")])

# A new definition of the circle is read before the free point gets its saved coordinates.
for path in (HYPERBOLA, LOCUS):
    for point in ("Point(d)", "PointIn(d)"):
        free = [run("d = Circle(P, 1)"), run(f"H = {point}")]
        if path is LOCUS:
            for before in ([make, update], [make, undo, redo]):
                case("undoafter", driver(path, "0.0004"), before + free + [delete("Z"), undo])
        else:
            case("undoafter", driver(path, "0.0004"), [make, update] + free + [reload_ggb, delete("Z")])
        case("undoafter", driver(path, "0.0004"),
             [make, update] + free + [run("SetCoords(H, 2, 2)"), delete("Z"), undo])

# Only members that refer to the point or a segment end follow it immediately.
for path in (HYPERBOLA, LOCUS):
    s = driver(path, "0.0004")
    for inputs in (["s = Segment(A, P)", "l = {s}", "H = Length(Element(l, 1))"],
                   ["l = {P, x(P), Segment(A, P), Circle(P, 1)}"],
                   ["l = {{P}, {P, A}}"],
                   ["G = (x(P), y(P))", "l = {G, P}", "H = Element(l, 2)"]):
        case("direct", s + inputs, [make, delete("Z"), update, delete("W")])

# An unrelated deletion, an undo and reading the file with no locus to move P.
for point in ("Point(d)", "PointIn(d)"):
    s = driver(LOCUS, "0.0004") + ["d = Circle(P, 1)", f"H = {point}"]
    case("readpath", s, [delete("Z"), undo, redo, reload_ggb])
    case("readpath", s, [make, update, delete("Z"), undo, redo, reload_ggb])
    case("readpath", driver(LOCUS, "0.0004"),
         [make, update, run("d = Circle(P, 1)"), run(f"H = {point}"), reload_ggb, delete("Z"), undo])

# A file read and repeated undos project a free point using the circle
# as it was while the construction was being read.
for point in ("Point(d)", "PointIn(d)"):
    for radius in ("1", "Distance(P, A)"):
        s = driver(LOCUS, "0.0004") + [f"d = Circle(P, {radius})", f"H = {point}", "h = x(H)"]
        case("circles", s, [delete("Z"), undo, redo, undo, redo, undo])
        case("circles", s, [make, delete("Z"), undo, redo, undo, reload_ggb])
        case("circles", s, [make, update, reload_ggb, reload_ggb, delete("Z"), undo])
        case("circles", driver(LOCUS, "0.0004"),
             [make, run(f"d = Circle(P, {radius})"), run(f"H = {point}"), run("h = x(H)"),
              delete("Z"), undo, reload_ggb])

# An edit after undo replaces the old redo branch. A second circle
# uses a locus that depends on a free point of the first one.
for point in ("Point(d)", "PointIn(d)"):
    s = driver(LOCUS, "0.0004") + ["d = Circle(P, 1)", f"H = {point}", "h = x(H)"]
    case("circles", s, [run("SetCoords(H, 2, 1)"), delete("Z"), undo,
                       run("SetCoords(H, 1.5, 1)"), delete("W"), undo, redo, undo])
    chain = s + ["j = Circle(B, 1)", "D = Point(j)", "G = Midpoint(D, H)",
                 "g = Locus(G, D)", "T = Point(g, 0.0004)",
                 "k = Circle(T, 1)", "K = Point(k)", "v = x(K)"]
    case("circles", chain, [delete("Z"), undo, redo, undo, reload_ggb])

# Deleting a locus leaves a second one whose sampled point reads P.
two = driver(LOCUS, "0.0004") + [pt("J", 0, 0), "k = 1", "j = Circle(J, 1)", "S = Point(j)",
        "Q = Point(f, 0.9996)", "V = (x(Q) + 1, y(Q))", "R = S + (x(P), k)"]
for changes in ([], [run("N = Locus(V, Q)"), setn("k", 2), run("O = Locus(V, Q)")]):
    case("kept", two, [make, update, run("M = Locus(R, S)")] + changes +
         [delete("Z"), undo, redo, delete("L"), delete("W"), reload_ggb])

# With the locus gone, a later edit must keep the place read by undo.
for point in ("Point", "PointIn"):
    for named in (False, True):
        free = [run("d = Circle(P, 1)"), run(f"H = {point}(d)")] if named else [
            run(f"H = {point}(Circle(P, 1))")]
        case("kept", two, [make, delete("L")] + free +
             [delete("Z"), undo, run("M = Locus(V, Q)"), delete("W"), reload_ggb])
        case("kept", two, free + [delete("Z"), undo, delete("W"), reload_ggb])

# A free point is placed on a temporary circle during the read. A
# second locus must not retain samples from that temporary projection.
for point in ("Point", "PointIn"):
    for moved in ([], [make, update]):
        case("kept", two + [f"H = {point}(Circle(P, 1))"],
             moved + [run("M = Locus(R, S)"), run("N = Locus(V, Q)"), setn("k", 2),
                      run("O = Locus(V, Q)"), delete("Z"), undo, redo,
                      delete("L" if moved else "W"), reload_ggb])

# After an undo a deleted label can be live again.
for entry in cases.cases:
    actions = [step["action"] for step in entry["steps"]]
    if entry["id"].startswith(("locusdriver-readpath-", "locusdriver-circles-", "locusdriver-kept-")) and "delete" in actions and "undo" in actions:
        entry["track_live_labels"] = True

cases.write()
