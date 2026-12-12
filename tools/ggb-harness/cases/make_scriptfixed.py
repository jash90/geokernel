"""The types and visibility flags that govern SetFixed."""

from caselib import Cases
from scriptlib import look, run

cases = Cases("scriptfixed")

cases.case("types", [
    "A = (0, 0)",
    "B = (1, 2)",
    "a = Slider(0, 10)",
    "n = 2",
    "d = Distance(A, B)",
    "s = Slope(Line(A, B))",
    "t = true",
    "b = n > 0",
    "angle = Angle(B, A, (4, 0))",
], [
    run('cb = Checkbox("Check")'),
    run("SetFixed(a, true, false)"),
    look("a", "fixed", "selectable"),
    run("SetFixed(n, true)"),
    look("n", "fixed"),
    run("SetFixed(d, true)"),
    look("d", "fixed"),
    run("SetFixed(s, true)"),
    look("s", "fixed"),
    run("SetFixed(t, true)"),
    look("t", "fixed"),
    run("SetFixed(b, true)"),
    look("b", "fixed"),
    run("SetFixed(cb, true, false)"),
    look("cb", "fixed", "selectable"),
    run("SetFixed(angle, true)"),
    look("angle", "fixed"),
    run("SetFixed(n, false)"),
    look("n", "fixed"),
])

cases.write()
