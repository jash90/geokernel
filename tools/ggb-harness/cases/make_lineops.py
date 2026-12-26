#!/usr/bin/env python3
"""Writes cases/lineops.json: the operators `∥`, `⟂` and `⊗` in expressions.

`∥` (`PARALLEL`) and `⟂` (`PERPENDICULAR`) test two lines: lines, segments,
rays, an equation line and the axes, also inline commands;
true and false results, undefined and degenerate operands, the tolerance of
the raw coefficients, chains with each other and with the comparisons,
precedence against `∈ && || ¬`, sums and unary minus, plain and LaTeX forms,
dependents after moves and redefinitions, a file round trip, a line picked
by `If`, lists and refused forms. `⊗` (`VECTORPRODUCT`) is the vector
product of two vectors or points,
a number: the same aspects, with products, quotients, sums and negation.

Cases the kernel cannot load yet are in `cases/reference/lineops.json`.
"""

from caselib import Cases, mv, pt, setn

cases = Cases("lineops")
case = cases.case


def text(label, source):
    return f"{label} = Text({source}, false)"


def reject(line, error):
    return {"action": "reject", "line": line, "error": error}


# ------------------------------------------------------- parallel
# Two lines are parallel or not, whichever way round and whichever spelling;
# an inline command is a line too.
case("parallel", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 1, 1), pt("D", 1, 3),
                  pt("E", 4, 0),
                  "g = Line(A, B)", "h = Line(C, D)", "k = Line(A, C)",
                  "ba = g ∥ g", "bb = g ∥ h", "bc = g ∥ Line(B, A)",
                  "bd = g ∥ Line(A, E)", "be = g ‖ h", "bf = g ∥ k",
                  'ta = "" + ba', "tb = Text(bb, false)", "tc = Text(be, false)",
                  "td = Text(bd, false)", "te = FormulaText(ba)", "tf = LaTeX(bf)"],
     [mv("C", 5, 0), mv("D", 5, 1), mv("C", 1, 1), mv("D", 1, 3)])
# Segments, rays, an equation line and the axes are lines.
case("parallel", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 3), "g = Line(A, B)",
                  "s = Segment(A, B)", "t = Segment(A, C)", "r = Ray(A, B)",
                  "q = Ray(C, A)", "m: x + 2y = 2",
                  "ba = s ∥ g", "bb = g ∥ s", "bc = t ∥ g", "bd = r ∥ g",
                  "be = q ∥ g", "bf = s ∥ t", "bg = Segment(A, C) ∥ g",
                  "bh = Ray(A, B) ∥ s", "bi = s ∥ Segment(B, C)", "bj = m ∥ g",
                  "bk = xAxis ∥ g", "bl = yAxis ∥ g",
                  'ta = "" + ba', "tb = Text(bg, false)", "tc = Text(bh, false)",
                  "td = Text(bj, false)", "te = LaTeX(bd)", "tf = FormulaText(be, false)"],
     [mv("B", 3, 3), mv("B", 4, 0)])
# A line whose points coincide (zero direction) is parallel to every line,
# itself included; a line through an undefined point (NaN coefficients) to
# nothing, not even to itself.
case("parallel", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "a = 1",
                  "g = Line(A, C)", "u = Line(A, B)", "U = (a, sqrt(a))",
                  "v = Line(U, (3, 1))",
                  "ba = u ∥ g", "bb = u ∥ u", "bc = g ∥ u", "bd = v ∥ g",
                  "be = v ∥ v", "bf = u ∥ v", "bg = v ∥ u",
                  "bh = g ∥ Line(A, B)", "bi = g ⟂ Line(A, B)",
                  'ta = "" + ba', "tb = Text(bb, false)", "tc = LaTeX(bd)",
                  "td = IsDefined(u)", "te = IsDefined(v)", "tf = Text(bh, false)"],
     [mv("B", 0, 0), setn("a", -1), mv("B", 2, 0), setn("a", 1), mv("B", 0, 1)])
# The tolerance: the products of the raw coefficients, compared within 1e-8,
# inclusive. A line through (0, 0) and (1, c) next to one through (0, 0)
# and (1, 0); the point follows the numbers, which keep all their digits.
case("parallel", [pt("A", 0, 0), pt("B", 1, 0), "cx = 1", "cy = 1", "C = (cx, cy)",
                  "g = Line(A, B)", "h = Line(A, C)", "b = g ∥ h", 't = "" + b'],
     [setn("cy", 1e-9), setn("cy", 1e-8), setn("cy", 2e-8), setn("cy", 0),
      setn("cx", 1e-9), setn("cx", 1), setn("cy", 1)])
# The same at a larger scale: the coefficients of the line through (0, 0)
# and (10000, 0) are ten thousand times larger.
case("parallel", [pt("A", 0, 0), pt("B", 10000, 0), "cx = 1", "cy = 1", "C = (cx, cy)",
                  "g = Line(A, B)", "h = Line(A, C)", "b = g ∥ h", 't = "" + b',
                  "d = IsDefined(h)"],
     [setn("cy", 1e-9), setn("cy", 1e-12), setn("cy", 2e-12), setn("cx", 1e4),
      setn("cy", 1)])
# `∥` and `⟂` chain with the comparisons; they bind looser than `∈` and a
# sum, and tighter than `&& || -> ⊕`.
case("parallel", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), pt("E", 5, 3),
                  "g = Line(A, B)", "h = Line(A, C)", "k = Line(C, (2, 3))",
                  "ba = g ∥ k", "bb = g ⟂ h", "bc = g ∥ k ∥ Line(C, E)",
                  "bd = g ∥ k ∥ h", "be = g ∥ h", "bf = g ∥ k && h ⟂ g",
                  "bg = g ∥ h || k ⟂ g", "bh = g ∥ h || h ⟂ g", "bi = ¬(g ∥ h)",
                  "bj = !(g ∥ k)", "bk = (g ∥ h) -> (k ⟂ g)",
                  "bl = (g ∥ k) ⊕ (h ⟂ g)", "bm = (g ∥ k) == true",
                  "bn = g ∥ k == true", "bo = true == g ∥ k",
                  "bp = (g ∥ k) + 1", "bq = 2 (g ∥ h)", "br = (g ∥ k) (h ⟂ g)",
                  "bs = -(g ∥ k)", "bt = (g ∥ h) - 1",
                  "bu = (g ∥ k) ∈ {true}", "bv = {(g ∥ k)} ∈ {{true}}",
                  "bw = {(g ∥ k)} ⊆ {true}",
                  text("t1", "bc"), text("t2", "bd"), text("t3", "bf"),
                  text("t4", "bh"), text("t5", "bi"), text("t6", "bk"),
                  text("t7", "bl"), text("t8", "bm"), text("t9", "bn"),
                  text("t10", "bo"), text("t11", "bp"), text("t12", "bq"),
                  text("t13", "br"), text("t14", "bs"), text("t15", "bt"),
                  text("t16", "bu"), text("t17", "bv"), text("t18", "bw"),
                  "t19 = FormulaText(bc, false, true)",
                  "t20 = FormulaText(bf, false, true)",
                  "t21 = FormulaText(bi, false, true)",
                  "t22 = FormulaText(bn, false)", "t23 = FormulaText(bn)"],
     [mv("C", 4, 3)])

# ------------------------------------------------------- perpendicular
case("perpendicular", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), pt("D", 2, 3),
                       pt("E", 2, 5),
                       "g = Line(A, B)", "h = Line(A, C)", "k = Line(B, D)",
                       "m = Line(C, (3, 3))",
                       "ba = g ⟂ g", "bb = g ⟂ h", "bc = h ⟂ g", "bd = g ⟂ k",
                       "be = g ⊥ h", "bf = g ⟂ Line(B, E)", "bg = g ⟂ h ⟂ m",
                       'ta = "" + bb', "tb = Text(be, false)", "tc = LaTeX(bb)",
                       "td = Text(bg, false)", "te = FormulaText(bd)"],
     [mv("D", 2, 1), mv("C", 2, 3)])
case("perpendicular", [pt("A", 0, 0), pt("B", 4, 0), pt("C", 0, 3), pt("E", 2, -1),
                       "g = Line(A, B)",
                       "s = Segment(A, B)", "t = Segment(A, C)", "r = Ray(A, B)",
                       "q = Ray(C, A)", "m: x + 2y = 2",
                       "ba = s ⟂ t", "bb = t ⟂ s", "bc = r ⟂ g", "bd = q ⟂ g",
                       "be = Segment(A, C) ⟂ g", "bf = Ray(A, C) ⟂ g",
                       "bg = s ⟂ Segment(B, C)", "bh = xAxis ⟂ yAxis",
                       "bi = m ⟂ Line(A, E)", "bj = m ⟂ yAxis",
                       'ta = "" + ba', "tb = Text(be, false)", "tc = Text(bf, false)",
                       "td = LaTeX(bi)", "te = FormulaText(bd, false)"],
     [mv("B", 3, 3), mv("B", 4, 0)])
# A line whose points coincide (zero direction) is perpendicular to every
# line, itself included; a line through an undefined point to nothing.
case("perpendicular", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "a = 1",
                       "g = Line(A, C)", "u = Line(A, B)", "U = (a, sqrt(a))",
                       "v = Line(U, (3, 1))",
                       "ba = u ⟂ g", "bb = u ⟂ u", "bc = g ⟂ u", "bd = v ⟂ g",
                       "be = v ⟂ v", "bf = u ⟂ v", "bg = g ⟂ u",
                       'ta = "" + ba', "tb = Text(bb, false)", "tc = LaTeX(bd)"],
     [mv("B", 0, 0), setn("a", -1), mv("B", 2, 0), setn("a", 1), mv("B", 0, 1)])
# A line through (0, 0) and (c, 1) next to one through (0, 0) and (1, 0);
# and the line through (0, 0) and (c, 0), which is undefined below the
# tolerance: its direction is too small. It stays parallel, and is
# perpendicular within the tolerance.
case("perpendicular", [pt("A", 0, 0), pt("B", 1, 0), "cx = 1", "C = (cx, 1)",
                       "D = (cx, 0)", "g = Line(A, B)", "h = Line(A, C)",
                       "n = Line(A, D)", "b = g ⟂ h", "c = g ∥ h", "d = g ∥ n",
                       "e = g ⟂ n", "f = IsDefined(n)",
                       't = "" + b', 'u = "" + d'],
     [setn("cx", 1e-9), setn("cx", 1e-8), setn("cx", 2e-8), setn("cx", 0),
      setn("cx", 1)])
# The same at a larger scale: the coefficients of the line through (0, 0)
# and (10000, 0) are ten thousand times larger.
case("perpendicular", [pt("A", 0, 0), pt("B", 10000, 0), "cx = 1", "C = (cx, 1)",
                       "g = Line(A, B)", "h = Line(A, C)", "b = g ⟂ h", 't = "" + b'],
     [setn("cx", 1e-9), setn("cx", 1e-12), setn("cx", 2e-12), setn("cx", 0)])
# Chains mixing both operators and the comparisons.
case("perpendicular", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "g = Line(A, B)",
                       "h = Line(A, C)", "k = Line(C, (2, 3))",
                       "ba = g ⟂ h ⟂ k", "bb = g ∥ k ⟂ h", "bc = g ⟂ h ⟂ g",
                       "bd = g ∥ h ∥ k", "be = (g ⟂ h) == (k ⟂ h)",
                       "bf = g ⟂ h ≠ k ⟂ h", "bg = (g ⟂ h) ∈ {true}",
                       "bh = {(g ⟂ h)} ⊆ {true}", "bi = ¬(g ⟂ h) && g ∥ k",
                       "bj = 1 - (g ⟂ h)", "bk = (h ⟂ g) (g ⟂ h)",
                       "bl = (g ⟂ h)^2", "bm = (g ⟂ h) ≠ (g ∥ h)",
                       text("t1", "ba"), text("t2", "bb"), text("t3", "bf"),
                       text("t4", "bi"), text("t5", "bj"), text("t6", "bl"),
                       "t7 = FormulaText(ba, false, true)",
                       "t8 = FormulaText(bb, false, true)",
                       "t9 = FormulaText(bm, false, true)",
                       "t10 = LaTeX(be)", "t11 = LaTeX(bd)"],
     [mv("C", 4, 3)])

# ------------------------------------------------------- vector product
# The vector product of two vectors or points is a number.
case("product", [pt("A", 1, 2), pt("B", 3, 4), "u = Vector((1, 2))",
                 "v = Vector(A, B)", "w = (0, 1)",
                 "ca = u ⊗ v", "cb = (1, 2) ⊗ (3, 4)", "cc = u ⊗ u",
                 "cd = A ⊗ B", "ce = u ⊗ A", "cf = w ⊗ B", "cg = u ⊗ (0, 1)",
                 "ch = u ⊗ w", "ci = v ⊗ u",
                 't = "" + ca', "ta = Text(ca, false)", "tb = LaTeX(ca)",
                 "tc = FormulaText(cb, false)", "td = Text(cd, false)",
                 "te = Text(ce, false)"],
     [mv("B", 5, 6), mv("A", 1, 2), mv("B", 3, 4)])
# An undefined operand gives an undefined product.
case("product", [pt("A", 1, 2), "a = 4", "U = (a, sqrt(a))", "u = Vector((1, 2))",
                 "V = Vector(U, A)",
                 "ca = U ⊗ A", "cb = u ⊗ (0/0, 1)", "cc = U ⊗ U",
                 "cd = u ⊗ (0, 0)", "ce = u ⊗ V",
                 'ta = "" + ca', "tb = Text(ce, false)"],
     [setn("a", -1), setn("a", 4)])
# `⊗` binds as tightly as a product and looser than a quotient, a power and
# a negation; a sum and a comparison are its operands with brackets.
case("product", ["u = Vector((1, 2))", "v = Vector((1, 0))", "a = 3",
                 "ba = u ⊗ v + 1", "bb = 1 + u ⊗ v", "bc = u ⊗ v * a",
                 "bd = u ⊗ (a v)", "be = u ⊗ (v + (0, 1))", "bf = (u + v) ⊗ v",
                 "bg = 2 u ⊗ v", "bh = -u ⊗ v", "bi = u ⊗ -v", "bj = (u ⊗ v)^2",
                 "bk = u ⊗ v (0, 1)", "bl = u ⊗ v == -2", "bm = u ⊗ v < -1",
                 "bn = ¬(u ⊗ v < -1)", "bo = u ⊗ v ∈ {-2}",
                 "bp = u ⊗ v / 2", "bq = u ⊗ (v / 2)", "br = abs(u ⊗ v)",
                 "bs = (u ⊗ v) (v ⊗ u)", "bt = 1 - u ⊗ v", "bu = u ⊗ v - 1",
                 "bv = (u ⊗ v < 0) && (v ⊗ u > 0)", "bw = If(a > 1, u, v) ⊗ v",
                 "bx = u ⊗ If(a > 1, u, v)", "by = Sequence(k u ⊗ v, k, 1, 3)",
                 "bz = {u ⊗ v, 2}",
                 text("t1", "ba"), text("t2", "bb"), text("t3", "bc"),
                 text("t4", "bd"), text("t5", "be"), text("t6", "bf"),
                 text("t7", "bg"), text("t8", "bh"), text("t9", "bi"),
                 text("t10", "bj"), text("t11", "bk"), text("t12", "bl"),
                 text("t13", "bm"), text("t14", "bn"), text("t15", "bo"),
                 text("t16", "bp"), text("t17", "bq"), text("t18", "bs"),
                 text("t19", "bu"), text("t20", "bw"), text("t21", "bx"),
                 "t22 = LaTeX(ba)", "t23 = LaTeX(bf)", "t24 = LaTeX(bm)",
                 "t25 = FormulaText(bd, false)", "t26 = Text(bs + 1, false)",
                 "t27 = Text(bz, false)", 't28 = "" + by'],
     [setn("a", 0)])

# ------------------------------------------------------- steps and files
# A file round trip keeps every operator; then the free points move and
# the dependent objects are redefined.
case("steps", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "g = Line(A, B)",
               "h = Line(A, C)", "k = Line(B, C)", "u = Vector((1, 2))",
               "v = Vector(A, B)",
               "ba = g ∥ h", "bb = g ⟂ h", "bc = g ∥ k", "bd = u ⊗ v",
               "be = g ∥ h ⟂ k", "bf = u ⊗ v + 1",
               'ta = "" + ba', "tb = Text(be, false)", "tc = LaTeX(bb)",
               "td = FormulaText(bf, false)"],
     [{"action": "reload_ggb"}, mv("C", 4, 0), {"action": "reload_ggb"}, mv("C", 0, 3),
      {"action": "redefine", "line": "ba = g ⟂ h"},
      {"action": "redefine", "line": "bd = v ⊗ u"},
      {"action": "redefine", "line": "be = g ⟂ h ∥ k"}])
case("steps", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "g = Line(A, B)",
               "h = Line(A, C)", "u = Vector((1, 2))", "v = Vector(A, B)",
               "ba = g ∥ h", "bb = g ⟂ h", "bc = u ⊗ v", 'ta = "" + ba',
               'tb = "" + bc', "tc = Text(bb, false)"],
     [mv("C", 2, 3), {"action": "redefine", "line": "ba = g ⟂ h"}, mv("C", 0, 3),
      {"action": "redefine", "line": "bc = u ⊗ u"},
      {"action": "redefine", "line": "bb = g ∥ h"}])
# A list of lines and a list of vectors: element by element, or every
# element with the other operand.
case("lists", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "g = Line(A, B)",
               "h = Line(A, C)", "s = Segment(A, B)", "u = Vector((1, 2))",
               "l = {g, h, s}", "m = {g, h}", "n = {Vector((1, 0)), (0, 1)}",
               "ba = {g, h} ∥ g", "bb = g ∥ {g, h}", "bc = {g, h} ∥ {g, h}",
               "bd = {g, h} ⟂ {h, g}", "be = l ∥ g", "bf = h ⟂ l",
               "bg = {g} ∥ {g, h}", "bh = m ⟂ m", "bi = u ⊗ n",
               'ta = "" + ba', 'tb = "" + bf', 'tc = "" + bi', "td = Text(ba, false)",
               "te = LaTeX(bd)"],
     [mv("C", 4, 0), mv("C", 0, 3), mv("B", 0, 0), mv("B", 2, 0)])

# A line picked by `If` is a line for `∥` and `⟂`.
case("conditional", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "g = Line(A, B)",
                     "h = Line(A, C)", "k = Line(B, C)", "a = 1",
                     "ba = If(a > 0, g, h) ∥ g", "bb = g ⟂ If(a > 0, g, h)",
                     "bc = If(a > 0, g, h) ∥ If(a < 0, g, h)",
                     "bd = If(a > 0, g, k) ⟂ k",
                     'ta = "" + ba', "tb = Text(ba, false)", "tc = Text(bb, false)"],
     [setn("a", -1), mv("C", 4, 0), setn("a", 1)])
# ------------------------------------------------------- refused forms
lines = "`∥` needs two lines"
perp = "`⟂` needs two lines"
cross = "`⊗` needs two vectors"
case("errors", [pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 3), "g = Line(A, B)",
                "h = Line(A, C)", "u = Vector((1, 2))", "f(x) = x",
                "k = Circle(A, B)", 't = "a"', "a = 3", "v = Vector((1, 0))",
                "n = {(1, 0), (0, 1)}",
                "b = g ∥ h"],
     [reject("w = 1 ∥ 2", lines), reject("w = 1 ‖ 2", lines),
      reject("w = A ∥ B", lines), reject("w = (1, 2) ∥ (3, 4)", lines),
      reject("w = u ∥ u", lines), reject("w = f ∥ f", lines),
      reject("w = g ∥ f", lines), reject("w = k ∥ g", lines),
      reject('w = t ∥ t', lines),
      reject("w = g ∥", "unexpected end of the expression"),
      reject("w = ∥ g", "unexpected `∥`"),
      reject("w = g ‖", "unexpected end of the expression"),
      reject("w = 1 ⟂ 2", perp), reject("w = 1 ⊥ 2", perp),
      reject("w = A ⟂ g", perp), reject("w = u ⟂ u", perp),
      reject("w = f ⟂ f", perp), reject("w = k ⟂ g", perp),
      reject("w = g ⟂", "unexpected end of the expression"),
      reject("w = ⟂ g", "unexpected `⟂`"),
      reject("w = 1 ⊗ 2", cross), reject("w = u ⊗ 1", cross),
      reject("w = 1 ⊗ u", cross), reject("w = g ⊗ h", cross),
      reject("w = u ⊗ g", cross), reject("w = u ⊗ f", cross),
      reject("w = true ⊗ u", cross), reject('w = "a" ⊗ u', cross),
      reject("w = u ⊗", "unexpected end of the expression"),
      reject("w = ⊗ u", "unexpected `⊗`"),
      reject("w = (1, 2) ⊗ (3, 4) ⊗ (5, 6)", cross),
      reject("w = u ⊗ a v", cross),
      reject("w = {1, 2} ⊗ (1, 2)", cross), reject("w = n ⊗ u", cross),
      reject("w = (g ∥ h) ⊗ u", cross),
      reject("w = (1, 2, 0) ⊗ (1, 0, 0)", "expected `)`"),
      reject("w = u ⊗ (1, 2, 0)", "expected `)`"),
      reject("w = g ∥ h < 1", "geometric objects cannot be used as arithmetic operands"),
      reject("w = g ∥ h ∈ {true}", lines),
      reject("w = g ∥ h + 1", "geometric objects cannot be used as arithmetic operands"),
      reject("w = -g ∥ h", "geometric objects cannot be used as arithmetic operands")])

# ------------------------------------------------------- sums and products
# What the text of `⊗` inherits from `plusString`, `minusString` and
# `multiplyString`: which operand of a sum, a difference or a product keeps
# its brackets, and what goes between two factors.
TEXTS = ["a + (a + b)", "a + (a - b)", "a - (a + b)", "a - (a - b)", "a + (a + (a + b))",
         "a + 2 (a + b)", "a + a b", "a - a b", "(a + b) + a", "(a - b) - a",
         "2 * (a + b)", "a * b", "a * (b * a)", "a * 2", "2 * a", "a * 2 * b",
         "a * (b + 2)", "(a + b) * a", "(a + b) * (a - b)", "a * sqrt(b)", "2 * sqrt(b)",
         "a * b^2", "a^2 * b", "2 * 3^a", "π * a", "a * π", "a * (b / 2)", "(a / 2) * b",
         "a * (-b)", "2 * (-b)", "-a * b", "a + (-b)", "a - (-b)",
         "a^b", "a^m", "a^(b + 1)", "a^(2 b)", "a^sqrt(b)", "a * 2^b", "2^a * b",
         "a * c", "2 * c", "a * m", "m * a",
         "a^(2!)", "a^(m!)", "a^(-m)", "a^-b"]
# `a + (b + c)` with the same letters in an expression object and in the
# text command, in plain form and in LaTeX
for first in range(0, len(TEXTS), 11):
    some = TEXTS[first:first + 11]
    case("texts", ["a = 3", "b = 5", "c = -4", "m = 1 / 2"]
         + [f"n{k} = {t}" for k, t in enumerate(some)]
         + [f"t{k} = Text(n{k}, false)" for k in range(len(some))]
         + [f"v{k} = FormulaText(n{k}, true)" for k in range(len(some))]
         + [f"l{k} = FormulaText(n{k}, false, true)" for k in range(len(some))]
         + [f"f{k} = LaTeX(n{k}, false)" for k in range(len(some))], [])
# ------------------------------------------------------- nested commands
# Commands that need objects of their own as operands.
case("nested", [pt("A", 1, 2), pt("B", 4, 1), pt("C", 2, 5), "g = Line(A, B)", "h = Line(A, C)",
                "c = Circle((0, 0), 2)", "q = Polygon(A, B, C)"]
     + [f"b{k} = {test}" for k, test in enumerate((
         "Line((0, 0), (1, 1)) ∥ xAxis", "Element({g, h}, 1) ∥ g", "Line(A, B) ∥ Line(B, C)",
         "Line(A, B) ⟂ PerpendicularLine(A, g)", "Segment(A, Midpoint(B, C)) ∥ g", "Tangent(C, c) ∥ g",
         "g ⟂ Tangent(B, c)", "PerpendicularLine(A, Line(B, C)) ⟂ Line(B, C)", "Midpoint(A, B) ∈ g",
         "Midpoint(A, B) ∈ Circle(A, B)", "Line(A, B) == Line(B, A)", "Centroid(q) == A",
         "Circle(A, B) == c", "Midpoint(A, B) ∈ Line(A, B)"))],
     [mv("A", 3, -1), {"action": "reload_ggb"}, mv("B", 0, 0), mv("A", 1, 1)])
cases.write()
