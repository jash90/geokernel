"""Small constructions for the desktop audit counterexamples."""

from caselib import Cases, mv

cases = Cases("auditfixes")
left, right = "a" * 33, "b" * 32
cases.case("labels", [
    f"{left} = 2",
    f"{right} = 3",
    f"product = {left}{right} + 0 {left}",
], [])
cases.case("conditional", [
    "result = If(" + "false, 0, " * 64 + "42)",
], [])
cases.case("locus", [
    "P = (0, 0)",
    "A = (1, 1)",
    "B = (3, 4)",
    "C = (sin(x(A)), 2)",
    "d = Distance(P, C)",
    "r = Distance(P, B)",
    "b = d == r",
    "c = LocusEquation(b, P)",
], [mv("P", 1, 0)])

cases.write()
