"""Statistics of separate arguments: `CmdOneListFunction` and
`CmdOneOrTwoListsFunction` wrap separate points into a list of points and
separate numbers into a list of numbers, and read a freehand function as the
list of its sample points. Lists of points, plain functions and mixed
arguments the reference refuses, and edits after the wrap.
"""

from caselib import Cases, mv, setn

cases = Cases("statwrap")

ONE_LIST = [
    "Mean", "Variance", "SD", "SampleVariance", "SampleSD", "MAD", "Median",
    "Q1", "Q3", "Mode", "GeometricMean", "HarmonicMean", "RootMeanSquare",
    "SigmaXX", "FitLineX", "FitLineY",
]
ALL = ONE_LIST + ["SXX"]


def labelled(prefix, commands, args):
    return [f"{prefix}_{{{i + 1}}} = {c}({args})" for i, c in enumerate(commands)]


def reject(line):
    return {"action": "reject", "line": line}


# == points

# Three free points wrap into a list of points.
cases.case("points", [
    "P = (1, 2)",
    "Q = (3, 5)",
    "R = (4, 4)",
] + labelled("m", ALL, "P, Q, R"), [mv("P", -2, 1), mv("Q", 4, 4), {"action": "reload_ggb"}])

# Two points: `SXX` takes them through its two-argument branch.
cases.case("points", [
    "P = (1, 2)",
    "Q = (3, 5)",
] + labelled("m", ALL, "P, Q"), [mv("Q", 1, 2), mv("Q", -1, 7)])

# Points written in place and points made by a command.
cases.case("points", [
    "A = (0, 0)",
    "B = (4, 1)",
    "M = Midpoint(A, B)",
] + labelled("m", ALL, "A, M, (2, 3), (5, -1)"), [mv("A", 2, 2), {"action": "add", "line": "n = Mean(A, B)"}, {"action": "undo"}])

# The same commands of a list of points.
cases.case("pointlist", [
    "P = (1, 2)",
    "Q = (3, 5)",
    "R = (4, 4)",
] + labelled("m", ALL, "{P, Q, R}"), [mv("R", 0, 0)])

# == numbers

# Separate numbers wrap into a list of numbers for every one-list command.
cases.case("numbers", [
    "a = 2",
    "b = 7",
] + labelled("m", ONE_LIST, "a, b, 3, 1"), [setn("a", -1), setn("b", 2)])

# == freehand

# A freehand function is read as the list of its sample points.
cases.case("freehand", [
    "l = {0, 4, 1, 3, 2, 5}",
    "f = Function(l)",
] + labelled("m", ONE_LIST, "f"), [
    {"action": "redefine", "line": "l = {-1, 2, 3, 1, 4, 0, 2}"},
    {"action": "reload_ggb"},
])

# A sample that depends on a number: the wrapped points are made once.
cases.case("freehand", [
    "a = 1",
    "f = Function({0, 4, a, 3, 2, 5})",
    "m = Mean(f)",
    "s = SigmaXX(f)",
    "g = FitLineY(f)",
    "h = FitLineX(f)",
    "k = Median(f)",
], [setn("a", 4), {"action": "reload_ggb"}, setn("a", -2)])

# Fewer samples and an undefined bound.
cases.case("freehand", [
    "a = 0",
    "f = Function({a, 4, 1, 3})",
    "g = FitLineY(f)",
    "s = SigmaXX(f)",
], [setn("a", 4), setn("a", 1)])

# == refused

cases.case("reject", [
    "P = (1, 2)",
    "Q = (3, 5)",
    "u = Vector((1, 1))",
    "g(x) = x^2",
    "n = 3",
], [reject(f"r = {c}(g)") for c in ALL]
   + [reject(f"r = {c}(P, 2)") for c in ("Mean", "Median", "FitLineY", "SigmaXX", "SXX")]
   + [reject(f"r = {c}(2, P)") for c in ("Mean", "FitLineY", "SigmaXX")]
   + [reject(f"r = {c}(P, Q, 2)") for c in ("Mean", "Mode", "FitLineX", "SXX")]
   + [reject(f"r = {c}(P, u)") for c in ("Mean", "FitLineY", "SXX")]
   + [reject(f"r = {c}(u, P, Q)") for c in ("Mean", "FitLineY", "SXX")]
   + [reject("r = SXX(1, 2)"), reject("r = SXX(1, 2, 3)"), reject("r = SXX(P)"),
      reject("r = Mean(P)"), reject("r = FitLineY(P)")])

# == edits

# Redefine the result, an input and delete a point the wrap reads.
cases.case("edit", [
    "P = (1, 2)",
    "Q = (3, 5)",
    "R = (4, 4)",
    "m = Mean(P, Q, R)",
    "g = FitLineY(P, Q, R)",
    "s = SXX(P, Q, R)",
], [
    {"action": "redefine", "line": "m = SigmaXX(P, Q)"},
    {"action": "redefine", "line": "P = Q + (1, 1)"},
    mv("Q", 0, 0),
    {"action": "delete", "label": "R"},
    {"action": "reload_ggb"},
])

# A wrap that becomes undefined and defined again.
cases.case("edit", [
    "t = 1",
    "P = If(t > 0, (1, 2))",
    "Q = (3, 5)",
    "R = (4, 4)",
] + labelled("m", ALL, "P, Q, R"), [setn("t", -1), setn("t", 2)])

cases.write()
