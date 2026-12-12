"""Algebra text of affine and projective images of curves in lists."""

from caselib import Cases, mv, setn

cases = Cases("listcurvetext")

cases.case("shearstretch", [
    "A = (-1, 2)", "B = (3, 4)", "a = Line(A, B)", "r = 2",
    "c = Curve(t, t^2, t, 0, 3)",
    "L = Shear({c}, a, r)", "M = Stretch({c}, a, r)",
    "p = Element(L, 1)", "q = Element(M, 1)",
    "textP = Text(p)", "textQ = Text(q)",
], [setn("r", 3), mv("A", 0, 2)])

cases.case("projective", [
    "m = {{2, 0, 1}, {0, 3, 2}, {1, 0, 1}}",
    "c = Curve(t, t^2, t, 0, 3)",
    "p = ApplyMatrix(m, c)", "L = ApplyMatrix(m, {c})", "q = Element(L, 1)",
    "textP = Text(p)", "textQ = Text(q)",
], [])

cases.case("inversion", [
    "O = (0, 0)", "r = 2", "k = Circle(O, r)",
    "c = Curve(t, t^2, t, 1, 3)", "L = Mirror({c}, k)", "p = Element(L, 1)",
    "textP = Text(p)",
], [setn("r", 3), mv("O", 0, -1)])

cases.write()
