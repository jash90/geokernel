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

cases.write()
