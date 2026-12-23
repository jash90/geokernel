"""Function-analysis output growth, including removable discontinuities."""

from caselib import Cases, setn

cases = Cases("rootgrowth")


def append(line):
    return {"action": "append", "line": line}


for command, function, start, end in [
    ("Root", "(x - 1) * (a*x - 1)", 0, 0.5),
    ("Extremum", "x^4 - a*x^2", -2, 2),
    ("TurningPoint", "x^5 - a*x^3", -2, 2),
    ("ComplexRoot", "(x - 1)^2 + a", 0, 1),
]:
    point = "z_{1}" if command == "ComplexRoot" else "A"
    cases.case(command.lower(), [f"a = {start}", f"f(x) = {function}", f"R = {command}(f)"],
               [setn("a", end), append(f"p = Distance({point}, (0, 0))"),
                setn("a", start), setn("a", end)])

for command, function in [("Roots", "x^2 - 4"), ("Extremum", "x^4 - 2*x^2")]:
    cases.case(command.lower() + "interval",
               ["b = -0.5", f"f(x) = {function}", f"R = {command}(f, -3, b)"],
               [setn("b", 3), append("p = Distance(A, (0, 0))"), setn("b", -0.5), setn("b", 3)])

cases.case("release", ["b = 0", "f(x) = x^2 - 4", "R = Roots(f, -3, b)"],
           [setn("b", 3), setn("b", 0), append("A = (9, 9)"), setn("b", 3)])

cases.case("hole", [
    "a = 1",
    "f(x) = ((x - 1) * (x - 2 + a)) / ((x - 1) * (x - 2))",
    "R = RemovableDiscontinuity(f)",
], [setn("a", 0), append("p = Distance(A, (0, 0))"), setn("a", 1)])

# Save and open a command whose algorithm removed some of its outputs.
reload = {"action": "reload_ggb"}


def run(line):
    return {"action": "run", "line": line}


ROOTS = ["b = 10", "f(x) = sin(x)", "R = Roots(f, 1, b)"]
GROWN = ["b = 4"] + ROOTS[1:]
EXTREMA = ["b = 10", "f(x) = sin(x)", "E = Extremum(f, 1, b)"]
VIEW_ROOTS = ["a = 4", "f(x) = (x - 1) (x^2 - a) + sin(x) / 10", "R = Root(f)"]
VIEW_EXTREMA = ["a = 2", "f(x) = x^4 - a x^2 + sin(x) / 10", "E = Extremum(f)"]

cases.case("freedtail", ROOTS, [setn("b", 4), reload, setn("b", 10), setn("b", 4)])
cases.case("freedtail", ROOTS, [
    setn("b", 4), run("R_{2} = (9, 9)"), reload, setn("b", 10)])
cases.case("freedtail", GROWN, [
    setn("b", 10), setn("b", 4), run("A = (9, 9)"), reload, setn("b", 10)])
cases.case("freedtail", EXTREMA, [setn("b", 3), reload, setn("b", 10), setn("b", 3)])
cases.case("freedtail", EXTREMA, [
    setn("b", 3), run("E_{2} = (9, 9)"), reload, setn("b", 10)])
cases.case("freedtail", VIEW_ROOTS, [setn("a", -1), reload, setn("a", 4), setn("a", -1)])
cases.case("freedtail", VIEW_EXTREMA, [setn("a", -1), reload, setn("a", 2), setn("a", -1)])

# The roots return before the document is saved.
cases.case("freedback", ROOTS, [
    setn("b", 4), setn("b", 10), reload, setn("b", 4), setn("b", 10)])
cases.case("freedback", GROWN, [
    setn("b", 10), setn("b", 4), setn("b", 10), reload, setn("b", 4), setn("b", 10)])
cases.case("freedback", GROWN, [
    setn("b", 10), setn("b", 4), run("A = (9, 9)"), setn("b", 10), reload, setn("b", 4),
    setn("b", 10)])
cases.case("freedback", EXTREMA, [
    setn("b", 3), setn("b", 10), reload, setn("b", 3), setn("b", 10)])
cases.case("freedback", VIEW_ROOTS, [
    setn("a", -1), setn("a", 4), reload, setn("a", -1), setn("a", 4)])
# With no root left the first point goes too, and returns under the name of the line.
cases.case("freedback", ["b = 7"] + ROOTS[1:], [
    setn("b", 10), run("d = x(A)"), setn("b", 2), setn("b", 10), reload, setn("b", 2),
    setn("b", 10)])
# The construction is rebuilt while its roots are lost.
cases.case("freedback", GROWN, [
    setn("b", 7), setn("b", 4), {"action": "undo"}, {"action": "redo"}, setn("b", 13),
    run("d = x(B)"), reload])

# An object that reads a lost output keeps its slot labelled.
cases.case("freedread", ROOTS + ["d = x(R_{2})"], [setn("b", 4), reload, setn("b", 3.5)])
cases.case("freedread", ROOTS + ["d = x(R_{3})"], [setn("b", 2), reload, setn("b", 2.5)])
cases.case("freedread", ROOTS + ["d = x(R_{2})"], [setn("b", 2), reload, setn("b", 2.5)])
cases.case("freedread", EXTREMA + ["d = x(E_{3})"], [setn("b", 1.5), reload, setn("b", 1.25)])
for case in cases.cases:
    if "-freed" in case["id"]:
        case["track_live_labels"] = True
        # The reader takes new and lost labels only from a case that runs a line.
        case["steps"].insert(1, run("u = 1"))

cases.write()
