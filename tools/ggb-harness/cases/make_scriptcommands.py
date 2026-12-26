"""GGBScript: what the scripting commands do to the construction, past the
forms the other script groups record.

`run` goes through `processAlgebraCommandNoExceptionHandling`, the entry of
the input bar, so it is also what a typed scripting command does.
"""

from caselib import Cases
from scriptlib import click, look, run, script

cases = Cases("scriptcommands")

UNDO = [{"action": "undo"}, {"action": "redo"}]

# == Delete: a plain copy, a cell range, fixed cells
cases.case("delete", [
    "a = 1", "b = a", "c = b + 1",
    "P = (1, 1)", "Q = P", "R = P + (1, 0)",
    "A1 = 2", "A2 = 3", "A3 = 4", "C1 = 5",
], [
    # the harness checks no cell reference of a construction line
    run("B1 = A1 + 1"),
    run("B3 = A3 + A2"),
    run("Delete(b)"),
    run("Delete(Q)"),
    run("SetFixed(B1, true)"),
    run("Delete(A1)"),
    run("Delete(B1)"),
    run("Delete(A2:A3)"),
    run("Delete(C1:C1)"),
    run("Delete(Missing1)"),
    run("Delete(C1, C1)"),
])

# == SetValue of a dependent object to the undefined number
cases.case("setvalueundefined", [
    "a = 1", "f(x) = a x", "v = Vector((a, 1))",
], [
    run("SetValue(f, ?)"),
    run("SetValue(v, ?)"),
    run("SetValue(a, 3)"),
])

# == SetValue of a dependent object whose ancestor is fixed in a cell
cases.case("deleteheld", [
    "d = 5", "e = d + 1",
], [
    run("A1 = e * 2"),
    run("SetFixed(A1, true)"),
    run("Delete(e)"),
    run("SetValue(d, 6)"),
])

# == SetCoords of a free line: its homogeneous coordinates
cases.case("setcoordsline", [
    "g: x + y = 1", "A = (0, 0)", "B = (1, 2)", "h = Line(A, B)",
], [
    run("SetCoords(g, 1, -2, 3)"),
    run("SetCoords(h, 1, 1, 1)"),
    run("SetCoords(A, 2, 3, 5)"),
] + UNDO + [
    run("SetCoords(g, 0, 0, 1)"),
    run("SetCoords(g, 1, 2)"),
])

# == Slider: the drawn track of every form
cases.case("sliderstyle", ["n = 1"], [
    run("a = Slider(0, 10)"),
    run("b = Slider(0, 10, 1, 1, 150)"),
    run("c = Slider(0, 10, 1, 1, 150, false, false, true, false)"),
    look("a", "thickness", "line_opacity"),
    look("b", "thickness", "line_opacity"),
    look("c", "thickness", "line_opacity"),
])

# == Delete of a line, a list and a dependent line that a fixed cell reads
cases.case("deletekinds", [
    "g: x + y = 1", "L = {1, 2}", "P = (1, 2)", "h = Line(P, (0, 0))",
], [
    run("A1 = Length(L)"),
    # a drawn number such as Slope(g) is not fixable (GeoNumeric.isFixable)
    run("B1 = Distance(P, g)"),
    run("C1 = Distance(P, h) + 1"),
    run("SetFixed(A1, true)"),
    run("SetFixed(B1, true)"),
    run("SetFixed(C1, true)"),
    run("Delete(L)"),
    run("Delete(g)"),
    run("Delete(h)"),
    run("SetCoords(P, 2, 3)"),
])

# == SetValue of a boolean from a boolean and from a number
cases.case("setvalueboolean", ["b = true"], [
    run("SetValue(b, false)"),
    run("SetValue(b, 1)"),
    run("SetValue(b, 0)"),
    run("SetValue(b, 2)"),
    run("SetValue(b, true)"),
])

# == Undo and redo of a script that clears a cell range
# The cells of the range are made by lines, because a snapshot does not list a cell again that came back.
CELLS = [run("A2 = 3"), run("A3 = 4"), run("s = Sum(A1:A3)"), script("P", "click", "Delete(A2:A3)"), click("P")]
cases.case("rangeundo", ["A1 = 2", "P = (1, 1)"], CELLS + UNDO[:1] + [run("t = A2 + A3")])
cases.case("rangeundo", ["A1 = 2", "P = (1, 1)"], CELLS + UNDO + UNDO[:1] + [run("t = A2 + A3")])

cases.write()
