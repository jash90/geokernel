#!/usr/bin/env python3
"""Writes cases/setops.json: the set operators on lists in expressions.

`∈` (element of), `⊆` and `⊂` (subset, strict subset) and `\\` (set
difference): true and false results, elements that are numbers, points,
vectors, texts, booleans, angles, segments, functions, lists and undefined
values, empty and nested lists, the tolerance of the equality behind them,
undefined list operands, their precedence against `+ - * ^ == < && || ¬`
and unary minus, chains, the definition and LaTeX forms through `Text`,
`FormulaText` and `LaTeX`, dependent results after moves and redefinitions,
a file round trip and refused forms.

Cases the kernel cannot load yet are in `cases/reference/setops.json`.
"""

from caselib import Cases, mv, pt, setn

cases = Cases("setops")
case = cases.case


def text(label, source):
    return f"{label} = Text({source}, false)"


# ------------------------------------------------------- element of
topic = "element"
case("element", ["b = 2 ∈ {1, 2, 3}", "c = 4 ∈ {1, 2, 3}", "d = {} ∈ {}",
                 "e = 1 ∈ {}", 't = "" + b', "u = FormulaText(b, false)",
                 "v = LaTeX(b)", text("w", "b")], [])
# The equality is `isEqual(a, b, 1e-8)` with strict bounds: values 1e-9,
# 1e-8 and 1e-7 apart, at magnitudes where 1e-8 is below one unit in the
# last place.
case("element", ["a = 2", "l = {1, 2, 3}", "b = a ∈ l", 't = "" + b',
                 text("u", "b")],
     [setn("a", 1), setn("a", 4), setn("a", 2.000000001), setn("a", 2.00000001),
      setn("a", 1.99999999), setn("a", 1e8),
      {"action": "redefine", "line": "l = {1E8 + 1}"},
      setn("a", 100000000), setn("a", 100000001), setn("a", 2),
      {"action": "redefine", "line": "l = {1, 2, 3}"}])
# A boolean is a number value, a text compares as a string, a point or a
# vector by its coordinates, an angle by its radians.
case("element", [pt("A", 1, 2), pt("B", 3, 4), "u = (1, 2)",
                 "ca = A ∈ {(1, 2), (3, 4)}", "cb = (1, 2) ∈ {A, B}",
                 "cc = u ∈ {A}", "cd = A ∈ {u}",
                 "ce = (1, 2) ∈ {(1, 2.00000001)}", "cf = (1, 2) ∈ {(1, 2.0000001)}",
                 't = "a"', 'cg = t ∈ {"a", "b"}', 'ch = "b" ∈ {t}',
                 'ci = "1" ∈ {1}', "cj = true ∈ {true}", "ck = true ∈ {1}",
                 "cl = 1 ∈ {true}", "cm = false ∈ {0}", "al = 30°",
                 "cn = al ∈ {30°}", "co = al ∈ {0.5235987755982988}",
                 "cp = 30° ∈ {al}"],
     [mv("B", 1, 2.00000001), mv("B", 1, 2.0000001), mv("B", 1, 2), mv("B", 3, 4)])
# An undefined value equals nothing, not even itself; infinity equals
# infinity. The empty set has no element and is an element of a list of
# lists; two lists are equal when their elements are.
case("element", ["d = 1 / 0", "ba = ? ∈ {1}", "bb = d ∈ {1}", "bc = 1 ∈ {?, 1}",
                 "bd = 1 ∈ {d}", "be = d ∈ {?}", "bf = d ∈ {d}", "bg = 1 ∈ {}",
                 "bh = {} ∈ {}", "bi = {1} ∈ {{1}, {2}}", "bj = {1, 2} ∈ {{1}, {2}}",
                 "bk = {1} ∈ {{1, 2}}", "bl = 1 ∈ {{1}, {2}}", "bm = {} ∈ {{}}",
                 "bn = {} ∈ {{1}}", "bo = {1} ∈ {1}", "n = Sequence(k, k, 1, 2)",
                 "bp = 1 ∈ n", "bq = {1} ∈ {n}", "br = n ∈ {{1, 2}}"],
     [{"action": "redefine", "line": "n = Sequence(k, k, 2, 3)"}])
# Functions compare as GeoGebra's `isEqualExtended` finds them (two sample
# points, then the expanded polynomials); a segment is its length next to a
# number and a segment next to a segment; other objects by their data.
case("element", ["f(x) = x", "g(x) = x + 0", "h(x) = x^2", "k(x) = (x + 1)^2",
                 "m(x) = x^2 + 2x + 1", "l = {g, h, k}", "ba = f ∈ l", "bb = g ∈ {f}",
                 "bc = f ∈ {g}", "bd = g ∈ {h}", "be = m ∈ {k}", "bf = m ∈ {h}",
                 pt("A", 1, 1), pt("B", 3, 1), "s = Segment(A, B)", "l1 = {s}",
                 "bg = s ∈ l1", "bh = Segment(A, B) ∈ l1", "bi = s ∈ {2}",
                 "bj = 2 ∈ {s}", "c = Circle(A, B)", "bk = c ∈ {c}",
                 "bl = {s, c} \\ {c}", "bm = {s, c} \\ {s}", "bn = s ∈ {3}"],
     [mv("B", 4, 1), mv("B", 2, 1), mv("B", 3, 1)])
# `∈` binds tighter than every comparison and looser than `\\`, a sum or a
# power; a chain with `∈` in a comparison links as the others do.
case("element", ["ba = 1 + 1 ∈ {1, 2, 3}", "bb = 2 * 3 ∈ {6}", "bc = 2^3 ∈ {8}",
                 "bd = -2 ∈ {-2}", "be = -2^2 ∈ {-4}", "bf = 2^2^2 ∈ {16}",
                 "bg = 1 ∈ {1} == true", "bh = true == 1 ∈ {1}", "bi = !(1 ∈ {1})",
                 "bj = 1 ∈ {1} && 2 ∈ {2}", "bk = 1 ∈ {2} || 2 ∈ {2}",
                 "bl = 1 ∈ {1} || 2 ∈ {2} && 3 ∈ {3}", "bm = 1 < 2 ∈ {true}",
                 "bn = 2 ∈ {2} < 3", "bo = (2 ∈ {2}) + 1", "bp = 2 + 1 ∈ {3} - 1",
                 "bq = 1 ∈ {1} ⊕ 2 ∈ {1}", "br = 1 ∈ {2} -> 2 ∈ {2}",
                 "bs = 1 ∈ {1} -> 2 ∈ {1}", "bt = 2 ∈ {2} ∈ {true}",
                 "bu = 1 ∈ {1, 2} \\ {1}", "bv = 2 ∈ {1, 2} \\ {1}",
                 "bw = 1 ∈ {1} == 1 ∈ {1}", "bx = 3 ∈ {1, 2, 3} ≠ 3 ∈ {1, 2}",
                 text("t1", "bi"), text("t10", "bj"), text("t13", "bm"),
                 text("t14", "bn"), text("t15", "bo"), text("t17", "bq"),
                 text("t18", "br"), text("t20", "bt"), text("t21", "bu"),
                 text("t23", "bw"), text("t24", "bx"), "t25 = FormulaText(bj, false)",
                 "t26 = FormulaText(bu, false)"], [])

# ------------------------------------------------------- subset
case("subset", ["ba = {1, 2} ⊆ {1, 2, 3}", "bb = {1, 4} ⊆ {1, 2, 3}",
                "bc = {} ⊆ {}", "bd = {1} ⊆ {}", "be = {1, 2, 2} ⊆ {1, 2}",
                "bf = {1, 2, 2} ⊂ {1, 2}", "bg = {1, 2} ⊂ {1, 2, 2}",
                "bh = {1, 2} ⊂ {1, 2, 3}", "bi = {1, 2} ⊂ {1, 2}", "bj = {} ⊂ {}",
                "bk = {} ⊂ {1}", "bl = {1} ⊂ {}", "bm = {1, 2} ⊆ {2, 1}",
                "bn = {2} ⊂ {1, 2}", "bo = {1, 2, 3} ⊆ {3, 2, 1}",
                "bp = {1, 2, 3} ⊂ {3, 2, 1}", 't = "" + ba', 'u = "" + bf',
                "v = FormulaText(ba, false)", text("w", "ba")], [])
case("subset", ["l = {1, 2, 3}", "m = {1, 2}", "b = m ⊆ l", "c = m ⊂ l", 't = "" + b',
                text("u", "b"), text("v", "c")],
     [{"action": "redefine", "line": "m = {1, 2, 3}"},
      {"action": "redefine", "line": "m = {4}"}, {"action": "redefine", "line": "m = {}"},
      {"action": "redefine", "line": "m = {1, 2, 2}"},
      {"action": "redefine", "line": "m = {1, 1.00000001, 3}"},
      {"action": "redefine", "line": "m = {1, 1.0000001, 3}"},
      {"action": "redefine", "line": "l = {1, 2, ?}"},
      {"action": "redefine", "line": "l = {?, ?}"},
      {"action": "redefine", "line": "m = {?, 1}"},
      {"action": "redefine", "line": "l = {1, 2}"}])
# An undefined element matches nothing, so a list that holds one is a subset
# of nothing but... not even of itself; a list of lists compares element by
# element; a boolean equals a number and an angle its radians.
case("subset", ["d = 1 / 0", "ca = {?} ⊆ {1}", "cb = {1} ⊆ {?, 1}", "cc = {d} ⊆ {d}",
                "cd = {1, d} ⊂ {1, d}", "ce = {{1}} ⊆ {{1}, {2}}",
                "cf = {{1, 2}} ⊆ {{1}, {2}}", "cg = {{1}} ⊂ {{1}, {2}}",
                "ch = {{1}} ⊂ {{1}}", "ci = {(1, 2)} ⊆ {(1, 2.00000001), 3}",
                "cj = {(1, 2)} ⊆ {(1, 2.0000001), 3}", 't = "a"',
                'ck = {"a"} ⊆ {t, "b"}', "cl = {1} ⊆ {true}", "cm = {true} ⊆ {1}",
                "cn = {30°} ⊆ {0.5235987755982988}", "co = {1} ⊆ {{1}, {2}}",
                "cp = {Sequence(k, k, 1, 2)} ⊆ {{1, 2}}",
                "cq = {{1, 2}} ⊆ {Sequence(k, k, 1, 2)}",
                "n = Sequence(k, k, 1, 2)", "cr = {n} ⊆ {{1, 2}}"],
     [{"action": "redefine", "line": "n = Sequence(k, k, 1, 3)"}])
# `⊆` and `⊂` chain like the comparisons: each list with the next, a
# conjunction. They bind looser than `∈`, `\\` and the sums; `∈` binds
# tighter, so `2 ∈ {2} < 3` compares the boolean.
case("subset", ["ba = {1} ⊆ {1, 2} ⊆ {1, 2, 3}", "bb = {2} ⊆ {1, 2} ⊆ {2}",
                "bc = {1} ⊂ {1, 2} ⊂ {1, 2, 3}", "bd = {1} ⊆ {1, 2} ⊂ {1, 2}",
                "be = {1} ⊆ {1} && {2} ⊆ {2}", "bf = {1} ⊆ {2} || {2} ⊆ {2}",
                "bg = !({1} ⊆ {2})", "bh = ({1} ⊆ {2}) + 1", "bi = {1} ⊆ {1} + 1",
                "bj = 1 + {1} ⊆ {1}", "bk = {1, 2} ⊆ {1, 2} \\ {2}",
                "bl = ({1, 2} \\ {2}) ⊆ {1}", "bm = {1} ⊆ {1} ⊆ {1} ⊆ {1}",
                text("t1", "ba"), text("t3", "bc"), text("t5", "be"),
                text("t8", "bh"), text("t11", "bk"), text("t12", "bl"),
                text("t13", "bm"),
                "t18 = FormulaText(ba, false)", "t19 = FormulaText(bc, false)",
                "t20 = FormulaText(be, false)"], [])

# ------------------------------------------------------- difference
case("difference", ["da = {1, 2, 3} \\ {2}", "db = {1, 2, 3} \\ {}", "dc = {} \\ {1}",
                    "dd = {1, 2, 2} \\ {2}", "de = {1, 2, 3} \\ {4}",
                    "df = {1, 2} \\ {2, 1}", "dg = {1, 2.00000001} \\ {2}",
                    "dh = {1, 2.0000001} \\ {2}", "di = {1, 2, 3} \\ {3, 1}",
                    "dj = {1, 2, 3} \\ {2} \\ {3}", "dk = {1, 2, 3} \\ ({2} \\ {3})",
                    "dl = {1, 2, 3} \\ ({1, 2} \\ {1})", 't = "" + da',
                    'u = "" + dd', "v = FormulaText(da)", "w = LaTeX(da)",
                    text("s1", "dj"), text("s2", "dk"), text("s3", "dl"),
                    "s4 = FormulaText(dk, false)", "s5 = FormulaText(dj, false)"], [])
# Points, texts, booleans and angles compare as for `∈`; an undefined
# element is kept, also against `?`; nested lists compare element by element.
case("difference", [pt("A", 1, 2), pt("B", 3, 4), "ea = {A, B} \\ {(1, 2)}",
                    "eb = {A, B} \\ {B}", "ec = {(1, 2), (3, 4)} \\ {B}",
                    "ed = {(1, 2.00000001)} \\ {(1, 2)}",
                    "ee = {(1, 2.0000001)} \\ {(1, 2)}", 't = "a"',
                    'ef = {t, "b"} \\ {"a"}', 'eg = {"a", "b"} \\ {t}',
                    "eh = {true, false} \\ {1}", "ei = {1, 0} \\ {true}",
                    "al = 30°", "ej = {al, 1} \\ {30°}", "ek = {30°} \\ {al}",
                    "d = 1 / 0", "el = {1, ?} \\ {1}", "em = {1, ?} \\ {?}",
                    "en = {1, d} \\ {d}", "eo = {d} \\ {d}", "ep = {1, 2} \\ {d}",
                    "eq = {{1}, {2}} \\ {{1}}", "er = {{1}, {2}} \\ {{3}}",
                    "es = {{1}, {2}} \\ {1}", "et = {{1}, {1}} \\ {{1}}",
                    "eu = {1, {1}} \\ {{1}}", "n = Sequence(k, k, 1, 2)",
                    "ev = {n} \\ {{1, 2}}", "ew = {1, 2} \\ n", 'u = "" + ea',
                    'v = "" + em'],
     [mv("B", 1, 2.00000001), mv("B", 1, 2.0000001), mv("B", 1, 2), mv("B", 3, 4),
      {"action": "redefine", "line": "n = Sequence(k, k, 2, 3)"}])
case("difference", ["l = {1, 2, 3}", "m = {2}", "d = l \\ m", "b = 2 ∈ m",
                    "c = {2} ⊆ l", 't = "" + d', text("u", "d")],
     [{"action": "redefine", "line": "m = {4}"}, {"action": "redefine", "line": "m = {}"},
      {"action": "redefine", "line": "m = {1, 3}"},
      {"action": "redefine", "line": "l = {}"},
      {"action": "redefine", "line": "l = {1, 2, 3}"},
      {"action": "redefine", "line": "m = {1.00000001, 3}"},
      {"action": "redefine", "line": "m = {1.0000001, 3}"},
      {"action": "redefine", "line": "m = Sequence(k, k, 3, 4)"},
      {"action": "redefine", "line": "l = Sequence(k, k, 1, 3)"},
      {"action": "redefine", "line": "m = {2, 2}"},
      {"action": "redefine", "line": "m = Reverse({3, 2})"}])
# A point object in a list literal follows its moves.
case("difference", [pt("A", 1, 2), "l = {A, (3, 4), (1, 2)}", "m = {(1, 2)}",
                    "d = l \\ m", "b = A ∈ {(1, 2)}", "c = {A} ⊆ m", "e = {A, (5, 6)} ⊂ l",
                    't = "" + d'],
     [mv("A", 5, 6), mv("A", 1, 2.00000001), mv("A", 1, 2.0000001), mv("A", 1, 2),
      mv("A", 5, 6)])
# `\\` binds looser than a sum, a product, a power and `∈`, and tighter
# than a comparison. It is left associative, and a second difference on
# the right keeps its brackets.
case("difference", ["qa = {4} \\ {2^2}", "qb = {4} \\ {2}^2", "qc = 1 ∈ {1, 2} \\ {1}",
                    "qd = 2 ∈ {1, 2} \\ {1}", "qe = ({1, 2} \\ {2}) ∈ {{1}}",
                    "qf = {1, 2} \\ {2} + 1", "qg = {1, 2} + 1 \\ {2}",
                    "qi = -{1} \\ {-1}",
                    "qj = {-1} \\ -{1}", "qk = {1, 2} ⊆ {1, 2} \\ {2}",
                    "ql = Length({1, 2, 3} \\ {2})", "qm = ({1, 2, 3} \\ {2}) * 2",
                    "qn = Sum({1, 2, 3} \\ {2})", "qo = {1, 2} \\ If(true, {2}, {1})",
                    "qp = If(true, {1, 2}, {1}) \\ {2}", "qq = {1, 2} \\ Sequence(k, k, 2, 2)",
                    "qr = Sequence(k, k, 1, 3) \\ {2}", "qs = {1, 2} \\ {} \\ {1}",
                    "qt = {1, 2} \\ ({} \\ {1}) \\ {1}", "qu = 1 ∈ {1} \\ ({} \\ {1})",
                    text("t1", "qc"), text("t5", "qe"), text("t6", "qf"),
                    text("t7", "qg"), text("t11", "qk"),
                    text("t15", "qo"), text("t19", "qs"), text("t20", "qt"),
                    text("t21", "qu"), "t22 = FormulaText(qk, false)",
                    "t23 = FormulaText(qo, false)"], [])

# ------------------------------------------------------- steps and files
# A file round trip keeps every operator; then the free number moves.
case("steps", ["a = 2", "l = {1, 2, 3}", "b = a ∈ l", "c = {1, 2} ⊆ l", "d = {1, 2} ⊂ l",
               "e = l \\ {2}", "f = {1} ⊆ {1, 2} ⊆ l", "g = l \\ {2} \\ {1}",
               "h = {1, 2} \\ ({2} \\ {1})", 't1 = "" + b', 't2 = "" + e', 't3 = "" + h',
               text("t4", "f"), text("t5", "g"), "t6 = FormulaText(f, false)",
               "t7 = FormulaText(g, false)"],
     [{"action": "reload_ggb"}, setn("a", 4), {"action": "reload_ggb"}, setn("a", 2)])
# An undefined list is read through the elements it still holds: an
# undefined `If` keeps undefined copies of its template's elements, an
# undefined `Sequence` has none. The results stay defined.
case("steps", ["a = 1", "u = If(a < 0, {1, 2})", "ba = 1 ∈ u", "bb = u ⊆ {1}",
               "bc = {1} ⊆ u", "bd = u ⊆ u", "be = u ⊂ {}", "bf = {} ⊂ u",
               "bg = u \\ {1}", "bh = {1} \\ u", "bi = u \\ {}", "bj = {} ⊂ {1} ⊆ u",
               't = "" + bg'],
     [setn("a", -1), setn("a", 1), setn("a", -1)])
case("steps", ["n = 1 / 0", "u = Sequence(k, k, 1, n)", "ba = 1 ∈ u", "bb = u ⊆ {1}",
               "bc = {1} ⊆ u", "bd = {} ⊂ u", "be = u \\ {1}", "bf = {1} \\ u",
               't = "" + be'],
     [{"action": "redefine", "line": "n = 3"},
      {"action": "redefine", "line": "n = 1 / 0"}])
# The operators inside `If` and `Sequence`.
case("steps", ["l = {1, 2, 3}", "a = 1", "d = If(a > 0, l, {5}) \\ {2}",
               "b = If(a > 0, l, {5}) ⊆ {1, 2, 3}", "c = 3 ∈ If(a > 0, l, {5})",
               "s = Sequence(k ∈ l, k, 1, 4)",
               "t = Sequence(Sequence(j ∈ l, j, k, k + 2), k, 1, 2)",
               "u = Sequence(k, k, 1, 4) \\ l"],
     [setn("a", -1), {"action": "redefine", "line": "l = {2, 3, 4}"}, setn("a", 1),
      {"action": "redefine", "line": "l = {1, 2, 3}"}])

# ------------------------------------------------------- refused forms
case("errors", ["l = {1, 2}", "b = 1 ∈ l"],
     [{"action": "reject", "line": "w = 1 ∈ 2", "error": "`∈` needs a list on its right"},
      {"action": "reject", "line": "w = {1} ∈ 2", "error": "`∈` needs a list on its right"},
      {"action": "reject", "line": "w = 1 ∈", "error": "unexpected end of the expression"},
      {"action": "reject", "line": "w = ∈ {1}", "error": "unexpected `∈`"},
      {"action": "reject", "line": 'w = "a" ∈ "a"', "error": "`∈` needs a list on its right"},
      {"action": "reject", "line": "w = 1 ⊆ {1}", "error": "`⊆` needs two lists"},
      {"action": "reject", "line": "w = {1} ⊆ 1", "error": "`⊆` needs two lists"},
      {"action": "reject", "line": "w = {1} ⊆", "error": "unexpected end of the expression"},
      {"action": "reject", "line": 'w = "a" ⊆ {"a"}', "error": "`⊆` needs two lists"},
      {"action": "reject", "line": "w = 1 \\ {1}", "error": "`\\` needs two lists"},
      {"action": "reject", "line": "w = {1} \\ 1", "error": "`\\` needs two lists"},
      {"action": "reject", "line": "w = {1} \\", "error": "unexpected end of the expression"},
      {"action": "reject", "line": "w = \\ {1}", "error": "unexpected `\\`"},
      {"action": "reject", "line": 'w = "a" \\ {"a"}', "error": "`\\` needs two lists"}])
# A point and a text object are not lists; the set-minus sign is not the
# set difference, whose only spelling is the backslash.
case("errors", [pt("A", 1, 2), 'text = "a"', "b = A ∈ {A}"],
     [{"action": "reject", "line": "w = A ∈ 3", "error": "`∈` needs a list on its right"},
      {"action": "reject", "line": "w = 1 ∈ A", "error": "`∈` needs a list on its right"},
      {"action": "reject", "line": "w = A ⊆ {A}", "error": "`⊆` needs two lists"},
      {"action": "reject", "line": "w = {A} ⊆ A", "error": "`⊆` needs two lists"},
      {"action": "reject", "line": "w = A \\ {A}", "error": "`\\` needs two lists"},
      {"action": "reject", "line": "w = {A} \\ A", "error": "`\\` needs two lists"},
      {"action": "reject", "line": "w = text \\ {1}", "error": "`\\` needs two lists"},
      {"action": "reject", "line": "w = (1, 2) ∈ 3", "error": "`∈` needs a list on its right"},
      {"action": "reject", "line": "w = (1, 2) ⊆ {(1, 2)}", "error": "`⊆` needs two lists"},
      {"action": "reject", "line": "w = {1} ∖ {1}", "error": "unexpected `∖`"},
      {"action": "reject", "line": "w = ({1, 2} \\ {1}", "error": "expected `)`"},
      {"action": "reject", "line": "w = {1, 2} \\)", "error": "unexpected `)`"}])

# ------------------------------------------------------- LaTeX of nested lists
# A list of lists of one length is a matrix in LaTeX; a list inside a row
# or beside a number is a list.
case("latex", ["da = {{1}, {2}} \\ {{1}}", "ta = LaTeX(da)",
               "tb = FormulaText({{1}, {2}} \\ {{1}})",
               "tc = FormulaText({{1}, {2}} ⊆ {{1}, {2}, {3}})",
               "td = FormulaText({1} ∈ {{1}, {2}})",
               "te = LaTeX({1, {1}} \\ {{1}})", "tf = LaTeX({{}})", text("tg", "da"),
               "th = LaTeX({{1, 2}, {3, 4}} \\ {{3, 4}})", 'ti = "" + da',
               "tj = LaTeX({{1}, {1}} \\ {{1}})"], [])

# A chain (`AND_INTERVAL`) keeps its brackets as an operand of a comparison,
# of `∈` and of a negation; a conjunction binds looser and needs none.
case("chaintext", ["a = 2", "ba = (1 < a < 3) == true", "bb = (1 < a < 3) ∈ {true}",
               "bc = true ≠ (1 < a < 3)", "bd = !(1 < a < 3)",
               "be = (1 < a < 3) && a > 1", "bf = a > 1 || (1 < a < 3)",
               "bg = ({1} ⊆ {1, 2} ⊆ {1, 2}) ∈ {true}",
               "bh = 1 < a < 3", "bi = (1 < a < 3) -> a > 5",
               text("t1", "ba"), text("t2", "bb"), text("t3", "bc"), text("t4", "bd"),
               text("t5", "be"), text("t6", "bf"), text("t7", "bg"), text("t8", "bh"),
               text("t9", "bi"), "t10 = FormulaText(ba, false)",
               "t11 = FormulaText(bb, false)", "t12 = FormulaText(bd, false)"],
     [{"action": "set_number", "label": "a", "value": 4.0}])

cases.write()
