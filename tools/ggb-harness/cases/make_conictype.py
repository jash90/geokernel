"""`Type(conic)`: the number of the type of a conic (`AlgoType`), for every
type, a conic that changes its type when a number or a point moves, an
undefined conic, edits and the arguments the reference refuses.
"""

from caselib import Cases, mv, setn

cases = Cases("conictype")

# == types

cases.case("types", [
    "c: x^2 + y^2 = 4",
    "e: 4x^2 + 9y^2 = 36",
    "h: x^2 - y^2 = 1",
    "p: y = x^2",
    "l: x^2 - y^2 = 0",
    "d: x^2 = 0",
    "q: x^2 = 1",
    "s: x^2 + y^2 = 0",
    "w: x^2 + y^2 = -1",
    "tc = Type(c)",
    "te = Type(e)",
    "th = Type(h)",
    "tp = Type(p)",
    "tl = Type(l)",
    "td = Type(d)",
    "tq = Type(q)",
    "ts = Type(s)",
    "tz = Type(w)",
], [])

# == moves

# A conic through five points changes its type as one moves.
cases.case("moves", [
    "A = (0, 2)",
    "B = (2, 0)",
    "C = (0, -2)",
    "D = (-2, 0)",
    "E = (1.414214, 1.414214)",
    "k = Conic(A, B, C, D, E)",
    "t = Type(k)",
], [mv("E", 1, 1), mv("E", 3, 3), mv("E", 1, 0)])

# A circle whose radius becomes zero and negative.
cases.case("moves", [
    "r = 2",
    "M = (1, 1)",
    "c = Circle(M, r)",
    "t = Type(c)",
    "u = 2 Type(c) + 1",
], [setn("r", 0), setn("r", -1), setn("r", 3)])

# A circle through two points that meet.
cases.case("moves", [
    "A = (0, 0)",
    "B = (3, 4)",
    "c = Circle(A, B)",
    "t = Type(c)",
], [mv("B", 0, 0), mv("B", 1, 0)])

# Parts of conics have the type of their conic.
cases.case("moves", [
    "A = (0, 0)",
    "B = (3, 0)",
    "C = (0, 3)",
    "a = CircularArc(A, B, C)",
    "s = CircularSector(A, B, C)",
    "e: x^2 + 4y^2 = 4",
    "b = Arc(e, 0, 2)",
    "ta = Type(a)",
    "ts = Type(s)",
    "tb = Type(b)",
], [mv("B", 0, 0), mv("B", 2, 1), {"action": "reload_ggb"}])

# == edits

cases.case("edit", [
    "a = 1",
    "k: x^2 + a y^2 = 1",
    "t = Type(k)",
], [
    setn("a", -1),
    setn("a", 0),
    {"action": "reload_ggb"},
    {"action": "delete", "label": "k"},
])

# == refused

cases.case("reject", [
    "A = (1, 2)",
    "f(x) = x^2",
    "g: y = 2x",
    "c = Circle(A, 2)",
], [
    {"action": "reject", "line": "t = Type(A)"},
    {"action": "reject", "line": "t = Type(f)"},
    {"action": "reject", "line": "t = Type(g)"},
    {"action": "reject", "line": "t = Type(1)"},
    {"action": "reject", "line": "t = Type(c, c)"},
    {"action": "reject", "line": "t = Type()"},
])

cases.write()
