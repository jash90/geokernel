"""Independent GGBScript copies and functions attached to a graphics view."""

from caselib import Cases, mv, setn
from scriptlib import click, run, script

cases = Cases("scriptcopies")

cases.case("parts", [
    "A = (0, 0)", "B = (4, 0)", "C = (0, 4)",
    "a = CircularArc(A, B, C)", "s = CircularSector(A, B, C)", "L = {}",
], [
    run("a_2 = CopyFreeObject(a)"),
    run("s_2 = CopyFreeObject(s)"),
    run("SetValue(L, 1, a)"),
    run("SetValue(L, 2, s)"),
    mv("B", 2, 0),
    run("la = Length(a_2)"),
    run("as = Area(s_2)"),
    run("SetValue(L, 2, s)"),
])

cases.case("functionundo", [
    "A = (0, 0)", "n = 2", "f(x) = n x + 1",
], [
    script("A", "click", "SetValue(n, 3)\ng = CopyFreeObject(f)\nSetValue(n, 4)"),
    click("A"),
    {"action": "undo"},
    {"action": "redo"},
])

cases.case("attachinvalid", [
    "n = 1", "f(x) = x^2", "A = (1, 2)",
], [
    run("g = AttachCopyToView(f, n)"),
    run("h = AttachCopyToView(f, n, (0, 0), (8, 6), (0, 600), (800, 0))"),
    run("B = AttachCopyToView(A, n)"),
    run("u = g(1)"),
    run("v = h(1)"),
    setn("n", 3),
    setn("n", 1),
])

cases.case("locus", [
    "A = (0, 0)", "B = (4, 0)", "C = (0, 3)",
    "l = ConvexHull({A, B, C})", "L = {}",
], [
    run("k = CopyFreeObject(l)"),
    run("SetValue(L, 1, l)"),
    mv("B", 5, 0),
    run("SetValue(L, 2, l)"),
])

cases.case("pie", [
    "n = 2", "A = (1, 2)", "p = PieChart({n, 3}, A, 4)", "L = {}",
], [
    run("q = CopyFreeObject(p)"),
    run("SetValue(L, 1, p)"),
    setn("n", 6),
    mv("A", 4, 2),
    run("SetValue(L, 1, p)"),
])

cases.case("zeroweightpie", ["n = 0", "p = PieChart({n, n})", "L = {}"], [
    run("q = CopyFreeObject(p)"),
    run("SetValue(L, 1, p)"),
    setn("n", 2),
])

cases.write()
