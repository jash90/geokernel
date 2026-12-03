"""Objects of the kinds whose saved forms docs/kinds.csv checks on import:
angles, functions, Booleans, implicit curves, functions of two variables and
pie charts, each in the forms the reference saves. `harness.sh ggb` writes
the files the oracle test of geo-import reads back.
"""

from caselib import Cases, mv, setn

cases = Cases("kindimport")

# == angle

cases.case("angle", ["α = 30°", "β = 2α", "γ = α + 15°"], [setn("α", 1)])
cases.case("angle", [
    "A = (2, 0)", "B = (0, 0)", "C = (1, 2)",
    "α = Angle(A, B, C)", "β = Angle(C, B, A)",
], [mv("C", -1, 2), mv("C", 1, -2)])
cases.case("angle", [
    "u = Vector((1, 0))", "v = Vector((1, 1))", "α = Angle(u, v)",
    "g: y = x", "h: y = -x + 1", "β = Angle(g, h)",
], [])
cases.case("angle", ["A = (3, 0)", "B = (0, 0)", "α = Angle(A, B, 40°)"], [mv("A", 1, 1)])

# == function

cases.case("function", ["f(x) = x^2 - 2x", "g(x) = 2f(x) + 1", "a = 3", "h(x) = a sin(x)"],
           [setn("a", -1)])
cases.case("function", ["f(x) = If(x < 1, x^2, 2 - x)", "g(x) = If(x > 0, sqrt(x))"], [])
cases.case("function", ["f(x) = x^3", "g = Function(f, -1, 2)"], [])
cases.case("function", ["f(t) = t^2 + 1", "g(x) = abs(x) + floor(x)", "h(x) = exp(-x^2)"], [])
cases.case("function", ["a = 2", "f(x) = x < a", "g(x) = x^2 < 1 ∧ x > 0"], [setn("a", 0)])

# == boolean

cases.case("boolean", ["b = true", "c = false", "d = b ∧ ¬c", "e = 3 < 2"], [])
cases.case("boolean", ["a = 2", "b = a > 1", "c = IsInteger(a)", "d = a ≟ 2"], [setn("a", 1.5)])

# == implicit

cases.case("implicit", ["c: x^3 + y^3 = 1", "d: x^4 + y^4 = 2x y"], [])
cases.case("implicit", ["a = 2", "c: x^3 - a y^2 = 1"], [setn("a", -1)])

# == functionnvar

cases.case("functionnvar", ["f(x, y) = x y + 1", "g(x, y) = sin(x) + y^2"], [])
cases.case("functionnvar", ["a = 2", "f(x, y) = a x - y", "q(x, y) = x^2 + y^2 < a"],
           [setn("a", 3)])
cases.case("functionnvar", ["f(u, v) = u^2 + v", "q(x, y) = x > 0 ∧ y < x"], [])

# == piechart

cases.case("piechart", ["p = PieChart({1, 2, 3})", "q = PieChart({2, 3}, (1, 1), 2)"], [])
cases.case("piechart", ["L = {1, 4, 2}", "p = PieChart(L, (0, 0), 3)"], [])

cases.write()
