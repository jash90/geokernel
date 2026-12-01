"""Scripting commands that wait for options and data functions: the background
colour of the view and `DataFunction`.
"""

from caselib import Cases, mv, setn
from scriptlib import click, look_at_view, run, script

cases = Cases("scriptdata")

UNDO, REDO = {"action": "undo"}, {"action": "redo"}
RELOAD, FILE = {"action": "reload"}, {"action": "reload_ggb"}
SEEN = look_at_view("background")

# == the background of the view

cases.topic("background")
# A name nobody knows is left out: the reference fails with a null colour.
OBJECTS = ["A = (1, 2)", "n = 0.5", 't = "blue"']
for line in ('SetBackgroundColor("red")', "SetBackgroundColor(red)", 'SetBackgroundColor("#80FF40")',
             'SetBackgroundColor("#8010FF40")', "SetBackgroundColor(t)", "SetBackgroundColor(n, 0, 1)",
             "SetBackgroundColor(2, -1, 0.2)",
             'SetBackgroundColor("#12")', "SetBackgroundColor(A)", "SetBackgroundColor(A, 1, 1)",
             "SetBackgroundColor(5)"):
    cases.case("background", OBJECTS, [SEEN, run(line), SEEN])
cases.case("background", OBJECTS, [
    script("A", "click", 'SetBackgroundColor("yellow")\nSetValue(n, n + 1)\nSetBackgroundColor(0, n / 4, 1)'),
    click("A"), SEEN, UNDO, SEEN, REDO, SEEN, FILE, SEEN,
])
cases.case("background", OBJECTS, [
    script("A", "click", 'SetBackgroundColor("green")'),
    click("A"), SEEN, click("A"), SEEN, UNDO, SEEN, REDO, SEEN,
])

# == data functions

cases.topic("datafunction")
X, Y = "{1, 2, 4, 7}", "{3, 5, 1, 2}"
READ = ["a = f(0.5)", "b = f(1)", "c = f(3)", "d = f(4)", "e = f(6.25)", "g = f(7)", "h = f(8)"]
for x, y in ((X, Y), ("{1, 1, 2}", "{3, 4, 5}"), ("{2}", "{5}"), ("{7, 4, 2, 1}", Y), ("{}", "{}"),
             ("{1, 2, 3}", "{1, 2}"), ("{1, 2}", "{1, 2, 3}"), ("{1, ?, 8}", "{0, 1, 2}")):
    cases.case("datafunction", [f"f = DataFunction({x}, {y})"] + READ, [])
cases.case("datafunction", ["f = DataFunction()", "a = f(1)"], [])
cases.case("datafunction", [f"l = {X}", f"m = {Y}", "f = DataFunction(l, m)"] + READ, [
    run("SetValue(m, 2, 9)"), run("SetValue(l, 4, 12)"),
])
cases.case("datafunction", ["n = 1", "l = {0, n, 3}", "m = {n, 2 n, 3}", "f = DataFunction(l, m)"] + READ, [
    setn("n", 2), setn("n", 0.25),
])
cases.case("datafunction", ["A = (1, 2)", "B = (3, 4)", "p = {A, B}", "f = DataFunction(x(p), y(p))"] + READ, [
    mv("B", 6, 1), mv("A", 2, 2),
])
cases.case("datafunction", [f"f = DataFunction({X}, {Y})", 't = "" + f', "k = Integral(f, 1, 4)",
                            "P = Point(f)", "r = 2 f(3) + 1"], [mv("P", 3, 3)])
cases.case("datafunction", [f"f = DataFunction({X}, {Y})", "a = f(3)"], [FILE, RELOAD])
cases.case("datafunction", ["n = 1"], [
    run(f"f = DataFunction({X}, {Y})"), run("a = f(3)"), run("DataFunction({1, 2}, n)"),
    run("DataFunction({1, 2})"), run(f"g = DataFunction({X}, {Y}, 2 x)"), UNDO,
])

cases.case("datafunction", [f"f = DataFunction({X}, {Y})", f"g = DataFunction({X}, {Y}, 2 x)", "e = DataFunction()",
                            "h = Function()", "p(x) = x^2 + f(x)", "q(x) = x^2 + e(x)", "r(x) = x^2 + h(x)",
                            's = "" + g', 't = "" + p', 'u = "" + q', 'v = "" + r', "w = FormulaText(p)"], [])

cases.write()
