"""Seeded command updates, text selections and repeated polygon definitions."""

from caselib import Cases
from scriptlib import click, run, script

cases = Cases("seededreplay")

cases.case("selection", [
    "sizes = {2, 4, 6}",
    "pool = Sequence(j * 10, j, 1, 10)",
], [
    run("SetSeed(1)"),
    run("n = RandomElement(sizes)"),
    run("values = Sequence(j * 10, j, 1, n)"),
    run("pick = RandomElement(values)"),
    run("rows = Sequence(RandomElement(pool), j, 1, n)"),
    run("check = RandomBetween(1, 10000)"),
    run("UpdateConstruction()"),
    run("UpdateConstruction()"),
])

cases.case("range", [
    "n = 3",
], [
    run("SetSeed(1)"),
    run("draws = Sequence(RandomBetween(1, 10000), j, 1, n)"),
    run("signs = Sequence(RandomDiscrete({-1, 1}, {0.5, 0.5}), j, 1, n)"),
    run("SetValue(n, 1)"),
    run("SetValue(n, 4)"),
    run("SetValue(signs, {1, 1, 1, 1})"),
    run("check = RandomBetween(1, 10000)"),
])

cases.case("text", [
    'groups = {{"one", "two"}, {"three", "four"}}',
    "choices = Join(groups)",
], [
    run("SetSeed(1)"),
    run("order = Shuffle(Sequence(4))"),
    run("chosen = Element(choices, Element(order, 2))"),
    run("UpdateConstruction()"),
])

cases.case("polygon", [
    "A = (0, 0)",
    "B = (4, 0)",
    "C = (0, 3)",
    "tri = Polygon(A, B, C)",
    "button = Button()",
], [
    run("SetSeed(1)"),
    run("n = RandomBetween(1, 10000) / 2"),
    script("button", "click", "tri = Polygon(A, B, C)"),
    click("button"),
    click("button"),
    run("check = RandomBetween(1, 10000)"),
])

cases.write()
