"""GGBScript: the click and update scripts of objects, the scripting commands
as a script runs them, and what an error leaves behind.

The steps `set_script`, `click` and `run` exist for this group; `click` and
`run` record whether the reference reported an error.
"""

from caselib import Cases, mv, setn


def script(label, event, text):
    return {"action": "set_script", "label": label, "event": event, "text": text}


def click(label):
    return {"action": "click", "label": label}


def run(line):
    return {"action": "run", "line": line}


cases = Cases("ggbscripts")

# == click

# The lines of a click script run in order; a click that changes nothing is no step.
cases.case("click", [
    "A = (1, 2)",
    "B = (0, 0)",
    "a = 1",
    "b = 2",
], [
    script("B", "click", "SetValue(a, a + 1)\n# a comment line\nSetCoords(A, 3, 4)\n\nSetValue(b, 10 a)"),
    click("B"),
    click("B"),
    script("A", "click", "SetValue(a, 100)"),
    click("A"),
    click("B"),
    run("SetCoords(B, 1, 1)"),
    click("B"),
    # A file read again keeps its scripts.
    {"action": "reload"},
    click("B"),
])

# A click runs the update scripts of what it changes; an update script
# does not start another one.
cases.case("nested", [
    "A = (1, 2)",
    "B = (0, 0)",
    "n = 0",
    "m = 0",
    "a = Slider(0, 10)",
    "b = a + 1",
], [
    script("A", "update", "SetValue(n, n + 1)"),
    script("b", "update", "SetValue(m, m + 10)"),
    script("a", "update", "SetValue(n, n + 100)"),
    script("B", "click", "RunUpdateScript(A)\nSetValue(a, 2)\nSetValue(a, 3)"),
    click("B"),
    run("RunClickScript(B)"),
    run("RunUpdateScript(b)"),
    click("A"),
])

# Construction lines, a free copy, a deletion and a bare definition.
cases.case("lines", [
    "A = (1, 2)",
    "B = (4, 6)",
    "n = 2",
], [
    script("B", "click", "C = Midpoint(A, B)\nF = CopyFreeObject(A)\nm = CopyFreeObject(n)\n(7, 8)\nDelete(A)"),
    click("B"),
    run("Rename(B, \"P\")"),
    run("SetCoords(F, 5, 5)"),
    mv("F", 6, 6),
    # The script names a deleted object: every line that needs it fails and
    # nothing changes.
    click("P"),
    run("D = (9, 9)"),
    run("Delete(F)"),
])

# The submitted text of an input box is `%0` of its click script.
cases.case("inputbox", [
    "a = 1",
    "field = $inputBox(a, _)",
], [
    script("field", "click", "SetValue(a, %0 + 1)"),
    click("field"),
    click("field"),
    run("SetValue(field, \"7\")"),
    click("field"),
])

# == update

# The update scripts of a changed slider and of the objects that read it.
cases.case("update", [
    "a = Slider(0, 10)",
    "b = a + 1",
    "c = 0",
    "d = 0",
    "e = 0",
], [
    script("a", "update", "SetValue(c, c + 1)"),
    script("b", "update", "SetValue(d, 10 c)"),
    script("e", "update", "SetValue(e, 1)"),
    setn("a", 2),
    setn("a", 3),
    setn("c", 50),
    setn("e", 7),
])

# An update script that changes its own object.
cases.case("selfupdate", [
    "a = Slider(0, 10)",
    "b = 0",
], [
    script("a", "update", "SetValue(a, Min(a + 1, 5))"),
    script("b", "update", "SetValue(b, b + 1)"),
    setn("a", 10),
    setn("b", 1),
])

# A moved point runs its update script, then those of its dependents.
cases.case("move", [
    "A = (1, 1)",
    "B = (0, 0)",
    "M = Midpoint(A, B)",
    "n = 0",
], [
    script("A", "update", "SetCoords(B, 2 x(A), 2 y(A))"),
    script("M", "update", "SetValue(n, n + 1)"),
    mv("A", 3, 1),
    mv("A", 2, 5),
    run("SetCoords(A, 1, 1)"),
])

# An error in an update script blocks the update scripts of the document.
cases.case("blocked", [
    "a = 1",
    "b = 1",
    "c = 0",
    "d = 0",
], [
    script("a", "update", "SetValue(q, 1)"),
    script("b", "update", "SetValue(c, c + 1)"),
    setn("a", 2),
    setn("b", 2),
    run("RunUpdateScript(b)"),
    setn("b", 3),
])

# == commands

cases.case("commands", [
    "A = (1, 2)",
    "a = 1",
    "f(x) = x",
    "L = {1, 2}",
    "s = Segment(A, (3, 3))",
], [
    run("SetValue(a, 3)"),
    run("SetCoords(A, 1, 2)"),
    run("Repeat(3, SetValue(a, a + 1))"),
    run("Execute({\"SetValue(a, a * 2)\", \"B = (4, 5)\"})"),
    run("Execute({\"SetCoords(B, %1, %2)\", \"SetValue(a, %1)\"}, 6, 7)"),
    run("ParseToNumber(a, \"2 + 3\")"),
    run("SetValue(a, 7)"),
    run("ParseToNumber(a, \"no number\")"),
    run("ParseToFunction(f, \"x^2 + a\")"),
    run("SetValue(L, {5, 6})"),
    run("UpdateConstruction()"),
    run("UpdateConstruction(2)"),
])

# A failed line is reported and the script goes on with the next line.
cases.case("errors", [
    "A = (1, 2)",
    "a = 1",
    "B = (0, 0)",
], [
    run("SetValue(q, 1)"),
    run("Delete(q)"),
    run("Repeat(0, SetValue(a, 1))"),
    run("Execute({\"SetValue(a, 1)\", \"nope\"})"),
    run("UpdateConstruction(1.5)"),
    run("SetValue(a, ?)"),
    run("ParseToNumber(a, \"4\")"),
    script("B", "click", "SetValue(a, 10)\nSetValue(q, 1)\nSetValue(a, a + 10)\nSetCoords(A, ?)"),
    click("B"),
    run("Rename(A, \"B\")"),
    run("Rename(A, \"x\")"),
    run("Rename(A, \"P\")"),
    mv("P", 4, 4),
    run("Delete(P)"),
    click("B"),
])

cases.write()
