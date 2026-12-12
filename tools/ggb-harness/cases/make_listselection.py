"""Dependent commands reading the selection of a GeoList."""

from caselib import Cases, setn
from scriptlib import run

cases = Cases("listselection")
cases.case("index", [
    "l = {10, 20, 30}",
    "i = SelectedIndex(l)",
    "v = SelectedElement(l)",
    "q = 2v",
], [run("SetValue(l, 3)"), {"action": "reload"}, {"action": "reload_ggb"}, run("SetValue(l, 0)")])
cases.case("template", [
    'l = {"one", "two", 3}',
    "t = SelectedElement(l)",
    "i = SelectedIndex(l)",
], [run("SetValue(l, 2)"), run("SetValue(l, 3)"), run("SetValue(l, 1)")])
cases.case("resize", [
    "n = 4",
    "l = Sequence(10k, k, 1, n)",
    "i = SelectedIndex(l)",
    "v = SelectedElement(l)",
], [run("SetValue(l, 4)"), setn("n", 2), setn("n", 4)])
cases.write()
