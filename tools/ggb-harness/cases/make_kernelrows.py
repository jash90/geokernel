"""Small witnesses for kernel parity rows."""

from caselib import Cases, mv

cases = Cases("kernelrows")

cases.case("lines", [
    "A = (0, 2)", "B = (1, 2)", "C = (1, 1)",
    "a = Line(A, B)", "b = Line(A, C)",
    "f(x) = a(x)", "g(x) = 1 + a(x)", "h(x) = b(2x)",
    "s = Text(f)", "t = Text(g)", "u = Text(h)",
    "r = FormulaText(h)",
], [mv("B", 2, 4), mv("B", 1, 2)])

cases.case("segments", [
    "A = (0, 0)", "B = (3, 0)", "C = (3, 4)",
    "s = Segment(A, B)", "t = Segment(B, C)",
    "l = {s, t}", "a = Sum(l)", "b = Sum({s, t})",
    "c = Sum(l, 1)", "d = Sum(l, {2, 3})",
], [mv("B", 0, 4)])

cases.case("geometrynumbers", [
    "A = (0, 0)", "B = (4, 0)", "C = (0, 3)",
    "p = Polygon(A, C, B)", "q = PolyLine(A, B, C)",
    "arc = CircularArc(A, B, C)", "sect = CircularSector(A, B, C)",
    "j = p == 6", "k = q == 9", "d = arc != 2 pi", "e = sect == 4 pi",
    "m = Sum({p, q, arc, sect})",
], [mv("C", 0, 2)])

cases.write()
