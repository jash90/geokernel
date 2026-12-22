"""Update-event order, dependent function values and seeded replacements."""

from caselib import Cases
from scriptlib import click, run, script

cases = Cases("scriptcascade")

cases.case("rootupdate", [
    "n = 3",
    "d = sqrt(n - 2)",
    "observed = 0",
], [
    script("n", "update", "SetValue(observed, d)"),
    run("SetValue(n, 1)"),
    run("SetValue(n, 6)"),
    run("SetValue(n, 11)"),
])

cases.case("functionvalue", [
    "a = 2",
    "f(x) = a * x",
    "g(x) = 2 * f(x) + a",
    "sample = g(4)",
    "button = Button()",
], [
    script("button", "click", 'ParseToFunction(f(x), "x + 1")'),
    click("button"),
    run("SetValue(a, 3)"),
])

cases.case("vectorcopy", [
    "P = (0, 0)",
    "Q = (1, 2)",
    "u = Vector(P, Q)",
    "button = Button()",
], [
    run("SetSeed(1)"),
    run("draws = Sequence(RandomBetween(1, 100), j, 1, 3)"),
    script("button", "click", "u = CopyFreeObject(Vector(P, P + (u + u)))"),
    click("button"),
    click("button"),
    run("P = CopyFreeObject((RandomBetween(1, 100), RandomBetween(1, 100)))"),
    run("check = RandomBetween(1, 10000)"),
])

cases.case("repeatrandom", [
    "pool = {1, 2, 3, 4, 5}",
], [
    run("SetSeed(1)"),
    run("order = Shuffle(pool)"),
    run("pick = Element(order, 2)"),
    run("order = Shuffle(pool)"),
    run("rows = Sequence(RandomBetween(1, 100), j, 1, 3)"),
    run("rows = Sequence(RandomBetween(1, 100), j, 1, 3)"),
    run("check = RandomBetween(1, 10000)"),
])

cases.case("field", [
    "count = 2",
    "components = Sequence(j * (x + y), j, 1, count)",
    "f(x, y) = Element(components, 1) + Element(components, 2)",
    "g(x, y) = x - y",
    "button = Button()",
], [
    script("button", "click", "path = SolveODE(-f, g, 1, 0, 0.4, 0.1)"),
    click("button"),
])

cases.write()
