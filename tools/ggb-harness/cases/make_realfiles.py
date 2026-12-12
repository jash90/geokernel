"""Real files: minimal constructions for the root causes the comparison of
real user files with the reference found (tools/ggb-harness real-files). Each
topic is typed from scratch; nothing comes from the files themselves.
"""

from caselib import Cases, mv, setn

cases = Cases("realfiles")

# == pathrestart

# A point on the graph of a function whose whole function becomes undefined
# (tan of a right angle) and defined again. `GeoFunction.pathChanged` reads
# the parameter back over the point's own z, which the undefined update left
# NaN: a point that can move comes back at x = 0 (TRAC-3494), a point with a
# parameter number stays undefined for that update and returns on the next.
cases.case("pathrestart", [
    "k = 45",
    "f(x) = tan(k°) x + 1",
    "A = Point(f)",
    "n = 0.3",
    "B = Point(f, n)",
], [mv("A", 2, 3), setn("k", 90), setn("k", 45), setn("k", 46), setn("n", 0.4)])

# == infinitepoint

# A point on the graph of a function that becomes infinite where the point
# is: `GeoFunction.pathChanged` puts the infinite value in as y, and
# `GeoPoint.setCoords` keeps a point with an infinite coordinate defined.
cases.case("infinitepoint", [
    "v = 2",
    "f(x) = 3 + x - x^2 / v",
    "A = Point(f)",
    "t = Text(A)",
    "d = y(A)",
], [mv("A", 2, 3), setn("v", 0), setn("v", 1), setn("v", 0)])

# RealFiles seeds the reference with 1 before loading each document.
cases.case("randomseed", [], [
    {"action": "run", "line": "SetSeed(1)"},
    {"action": "add", "line": "r = RandomUniform(0, 1)"},
    {"action": "add", "line": "s = 2r"},
])

cases.write()
