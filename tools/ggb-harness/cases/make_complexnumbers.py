"""Complex numbers: the imaginary unit, the complex arithmetic with points and
vectors, the functions of a complex number, a function applied to one, lists,
texts, the coordinate styles, redefinitions, files and the lines the reference
refuses.
"""

from caselib import Cases, mv, setn

cases = Cases("complexnumbers")

# == input

# The ways to write a complex number, and what reads a free one.
cases.case("input", [
    "A = 1 + 2i",
    "B = 2 + 3ί",
    "C = i",
    "D = 3i",
    "E = 2 i",
    "F = -i",
    "G = (1 + i) (2 - i)",
    "H = 1 - i",
    "J = A + 1",
    "K = C * A",
    "L = D / 2",
    "t = Text(A)",
    "u = Text(J)",
    "s = SurdText(A)",
    "v = Text(D)",
    "w = Text(G)",
    "xt = Text(K)",
], [mv("A", 3, 4), mv("A", -2, 5), mv("C", 2, -1)])

# A label `i` names an object: the sign `ί` and the unit after a number stay.
cases.case("ilabel", [
    "i = 7",
    "k = 2 + 3i",
    "H = 2 + 3ί",
    "M = i * ί",
    "n = i^2",
    "o = 2i",
    "p = i i",
    "q = -i + i",
    "t = Text(H)",
    "u = Text(M)",
], [setn("i", -3), setn("i", 2)])

# == arithmetic

cases.case("arithmetic", [
    "A = 1 + 2i",
    "B = 3 - 4i",
    "C = A + B",
    "D = A - B",
    "E = A * B",
    "F = A / B",
    "G = A + 1",
    "H = 1 - A",
    "I = A * 2",
    "J = 2 * A",
    "K = -A",
    "L = A^2",
    "M = A^3",
    "N = A^(-1)",
    "O = A^(1/2)",
    "T = A / 2",
    "U = 2 / A",
    "V = A + 0 i",
    "W = 0 + 0i",
    "X = A / 0",
    "Y = 0 / A",
    "t = Text(E)",
    "u = Text(F)",
    "v = Text(O)",
    "w = Text(X)",
], [mv("A", 3, 4), mv("B", -1, 1)])

cases.case("powers", [
    "A = 1 + 2i",
    "B = A^i",
    "C = i^A",
    "D = 2^A",
    "E = A^2.5",
    "F = A^(-2)",
    "G = A^A",
    "H = ℯ^A",
    "I = A^(1 + i)",
    "J = (1 + i)^A",
    "K = i^i",
    "L = (-1)^i",
    "t = Text(B)",
    "u = Text(K)",
    "v = Text(L)",
], [mv("A", 0.5, -0.5)])

# == points and vectors as operands

cases.case("points", [
    "A = (1, 2)",
    "B = (3, 4)",
    "C1 = A + B",
    "C2 = A + 1",
    "C3 = 1 + A",
    "C4 = A - 1",
    "C5 = 1 - A",
    "C6 = A * B",
    "C7 = A / B",
    "C8 = 1 / A",
    "C9 = A * 2",
    "C10 = A^2",
    "C11 = A^3",
    "C12 = A^2.5",
    "C13 = sqrt(A)",
    "C14 = A / 0",
    "C15 = 0 / A",
    "C16 = A - A",
    "C17 = -A",
    "t = Text(C1)",
    "u = Text(C2)",
    "v = Text(C7)",
    "w = Text(C8)",
    "xt = Text(C10)",
    "yt = Text(C13)",
    "zt = Text(C14)",
], [mv("A", 2, -1), mv("B", 0, 2)])

cases.case("vectors", [
    "v = (1, 2)",
    "w = (3, 4)",
    "d1 = v * w",
    "d2 = v + 1",
    "d3 = 1 - v",
    "d4 = v / 2",
    "d5 = v^2",
    "D6 = v / w",
    "D7 = 1 / v",
    "D8 = v^w",
    "D9 = sqrt(v)",
    "d10 = v - v",
    "d11 = -v",
    "t = Text(d2)",
    "u = Text(D6)",
    "v1 = Text(D7)",
    "w1 = Text(D9)",
], [mv("v", 2, -1), mv("w", 0, 2)])

cases.case("mixed", [
    "A = 1 + 2i",
    "B = (3, 4)",
    "v = (1, 2)",
    "C = A + v",
    "D = v + A",
    "E = B + v",
    "F = A + B",
    "G = B + A",
    "H = A - v",
    "I = v - A",
    "J = A * v",
    "K = v * A",
    "L = A / v",
    "M = v / A",
    "N = A^v",
    "O = v^A",
    "P = B^2",
    "Q = B^v",
    "R = A^B",
    "S = B^A",
    "T = B * A",
    "t = Text(E)",
    "u = Text(F)",
    "w = Text(J)",
    "xt = Text(Q)",
    "yt = Text(T)",
], [mv("A", 0.5, 1), mv("v", 2, -1)])

# == functions of a complex number

cases.case("functions", [
    "A = 3 + 4i",
    "b = real(A)",
    "c = imaginary(A)",
    "D = conjugate(A)",
    "e1 = arg(A)",
    "f = alt(A)",
    "g = abs(A)",
    "h = x(A)",
    "k = y(A)",
    "M = floor(A)",
    "N = round(A)",
    "O = ceil(A)",
    "P = sqrt(A)",
    "Q = exp(A)",
    "R = ln(A)",
    "T = sin(A)",
    "U = cos(A)",
    "W = tan(A)",
    "Yh = sinh(A)",
    "Zh = cosh(A)",
    "Th = tanh(A)",
    "Bs = arcsin(A)",
    "Cs = arccos(A)",
    "Ds = arctan(A)",
    "e2 = sqrt(-4)",
    "Fs = sqrt(3 + 4i)",
    "t1 = Text(D)",
    "t2 = Text(M)",
    "t3 = Text(P)",
    "t4 = Text(Q)",
    "t5 = Text(T)",
    "t6 = Text(Yh)",
    "t7 = Text(Bs)",
    "t8 = Text(R)",
], [mv("A", -1, 2), mv("A", 0, 1)])

# == functions of a Cartesian point, and comparisons

cases.case("cartesianfunctions", [
    "B = (3, 4)",
    "b = real(B)",
    "c = imaginary(B)",
    "D = conjugate(B)",
    "e1 = arg(B)",
    "f = alt(B)",
    "g = abs(B)",
    "H = sqrt(B)",
    "J = exp(B)",
    "K = sin(B)",
    "L = cos(B)",
    "M = tan(B)",
    "N = arcsin(B)",
    "O = ln(B)",
    "P = floor(B)",
    "Q = round(B)",
    "R = ceil(B)",
    "S = B^0.5",
    "t1 = Text(D)",
    "t2 = Text(H)",
    "t3 = Text(J)",
    "t4 = Text(K)",
    "t5 = Text(e1)",
    "t6 = Text(f)",
    "t7 = Text(P)",
    "t8 = Text(R)",
    "t9 = Text(O)",
    "t10 = Text(N)",
], [mv("B", -1, 2)])

cases.case("compare", [
    "A = 1 + 2i",
    "B = (3, 4)",
    "C = 1 + 2i",
    "x1 = A == B",
    "y1 = A != B",
    "z3 = A == C",
    "w1 = A != C",
    "k1 = A == 1",
    "m1 = A != 1",
    "n1 = B == (3, 4)",
    "o1 = IsDefined(A)",
    "t = Text(x1)",
    "u = Text(y1)",
    "v = Text(w1)",
    "w = Text(k1)",
], [mv("A", 3, 4), mv("C", 1, 2)])

# == a function applied to a complex argument

cases.case("function", [
    "f(x) = x^2 + 1",
    "A = f(1 + i)",
    "g(x) = x^2 - 2x + 5",
    "B = g(2 + i)",
    "h(x) = sin(x)",
    "C = h(i)",
    "k(x) = ℯ^x",
    "D = k(1 + i)",
    "a = 1",
    "m(x) = x^2 + a",
    "E = m(1 + i)",
    "t = Text(A)",
    "u = Text(B)",
    "w = Text(C)",
    "xt = Text(D)",
    "yt = Text(E)",
], [setn("a", -1), setn("a", 3)])

# == lists

cases.case("lists", [
    "l = {1 + i, 2 - i, i}",
    "m = l + 1",
    "n = 2 l",
    "o = l * l",
    "p = l / l",
    "q = sqrt(l)",
    "r = conjugate(l)",
    "s = l - 1",
    "yt = First(l, 2)",
    "rl = Reverse(l)",
    "a = Text(l)",
    "b = Text(m)",
    "c = Text(o)",
    "d = Text(p)",
    "et = Text(q)",
    "f = Text(r)",
    "g = Text(s)",
    "h = Text(yt)",
    "k = Text(rl)",
], [])

cases.case("folds", [
    "l = {1 + i, 2 - i, i}",
    "S = Element(l, 2)",
    "T = l(1)",
    "U = Sum(l)",
    "s1 = {1 + i, 2 + i}",
    "s2 = {1 + i, 2}",
    "V = Sum(s1)",
    "W = Sum(s2)",
    "P = Product(l)",
    "Q = Product({1 + i, 2 - i})",
    "R = Product({(1, 2), (3, 4)})",
    "N = Product({1 + i, 2})",
    "O = Product({(1, 2), 3})",
    "xt = Sequence(k i, k, 1, 4)",
    "F = Product(k i, k, 1, 3)",
    "G = Sum(k i, k, 1, 3)",
    "yt = Sequence(i^k, k, 1, 4)",
    "t = Text(S)",
    "u = Text(T)",
    "w = Text(U)",
    "zt = Text(P)",
    "a = Text(xt)",
    "b = Text(yt)",
], [])

cases.case("arguments", [
    "f(x) = x^2",
    "A = (3, 4)",
    "v = (3, 4)",
    "W = 1 + 2i",
    "a = f((3, 4))",
    "b = f((3; 4))",
    "d = f((2; 30°))",
    "e = f(A)",
    "k = f(v)",
    "B = (2; 30°)",
    "m = f(B)",
    "g(x) = x > 1",
    "n = g(A)",
    "o = g((0, 4))",
    "q = W ⊗ A",
    "r = v ⊗ W",
    "s = B ⊗ A",
    "F = Product({A, 2})",
    "t = f(A + B)",
    "u = f((2; 30°) + A)",
], [mv("A", -1.0, 2.0)])

cases.case("listobjects", [
    "W = 1 + 2i",
    "A = (3, 4)",
    "l = {W, A}",
    "m = {W}",
    "n = {A, W}",
    "o = l + 1",
    "p = Zip(W + k, k, {1, 2})",
    "q = Sequence(W + k, k, 1, 2)",
    "r = Sequence(k W, k, 1, 2)",
    "yt = Append(l, 1 + i)",
    "zt = Join({l, l})",
    "a = Text(l)",
    "b = Text(m)",
    "c = Text(n)",
    "d = Text(o)",
    "et = Text(p)",
    "f = Text(r)",
    "k = Text(yt)",
], [mv("A", 1, 1)])

# == texts

cases.case("texts", [
    "A = 1 + 2i",
    "t1 = Text(A)",
    "t2 = FormulaText(A)",
    "t3 = LaTeX(A)",
    "t4 = SurdText(A)",
    "t5 = Text(A, true)",
    "t6 = Text(\"\" + A)",
    "t7 = Text(\"A = \" + A)",
    "B = A + 1",
    "t8 = Text(B)",
    "t9 = FormulaText(B)",
    "t10 = LaTeX(B)",
    "t11 = Text(B, true)",
    "t12 = SurdText(B)",
    "C = A * A",
    "t13 = Text(C)",
    "t14 = FormulaText(C)",
    "t15 = LaTeX(C)",
    "t16 = Text(\"x = \" + (1 + i))",
    "t17 = Text(\"\" + (2 + 3i))",
], [mv("A", 3, -4)])

cases.case("literals", [
    "t1 = Text(1 + 2i)",
    "t2 = Text(i)",
    "t3 = Text(-i)",
    "t4 = Text(2i)",
    "t5 = Text(1 + 0i)",
    "t6 = Text(0 + 0i)",
    "t7 = Text(1 + 2.5i)",
    "t8 = Text(-0.5 - 0.25i)",
    "t9 = Text(1000000i)",
    "t10 = Text(123456789 + 987654321i)",
    "t11 = Text(2 + 4ί)",
    "t12 = Text(1/3 + 2/3 i)",
    "t13 = Text(100000 + 200000i)",
    "t14 = Text(1E20 + 2E20 i)",
    "t15 = Text(0.001 + 0.002i)",
    "t16 = Text(sqrt(2) + sqrt(3) i)",
    "t17 = Text(sqrt(2) + 2 sqrt(3) i)",
    "t18 = Text(1 + i)",
    "t19 = Text(1 - i)",
    "t20 = Text(2 - 3i)",
    "t21 = Text(3 + i)",
    "t22 = Text(2 + 2i)",
    "t23 = Text((1 + i)^2)",
    "t24 = Text(sqrt(-1 + 0i))",
    "t25 = Text(sqrt(-4))",
    "t26 = Text((-1)^(1/2))",
    "t27 = Text(exp(i pi))",
    "t28 = Text(exp(i pi / 3))",
    "t29 = Text(1 / i)",
    "t30 = Text(conjugate(1 + i))",
], [])

cases.case("surdtext", [
    "A = 1 + 2i",
    "B = (1, 2)",
    "C = sqrt(2) + sqrt(3) i",
    "t1 = SurdText(A)",
    "t2 = SurdText(1 + 2i)",
    "t3 = SurdText(B)",
    "t4 = SurdText(1 + sqrt(2) + (2 sqrt(3) - 1) i)",
    "t5 = SurdText(sqrt(2) + i)",
    "t6 = SurdText(2 + 3i)",
    "t7 = Text(SurdText(A) + \"!\")",
    "t8 = SurdText(1 + 2.5i)",
    "t9 = SurdText(1/3 + 2/3 i)",
    "t10 = SurdText(1E20 + 2E20 i)",
], [mv("A", 3, 4)])

# == conversions and polar pairs

cases.case("convert", [
    "A = 1 + 2i",
    "v = (1, 2)",
    "w = ToComplex(v)",
    "P = w + 1",
    "Q = ToPolar(A)",
    "R = ToPoint(A)",
    "B = (5, 6)",
    "S = ToComplex(B)",
    "T = ToPoint(S)",
    "t = Text(w)",
    "u = Text(P)",
    "xt = Text(Q)",
    "yt = Text(R)",
    "zt = Text(S)",
    "a = Text(T)",
], [mv("A", -1, 1), mv("v", 3, -2)])

cases.case("polar", [
    "A = (5; 53°)",
    "B = A + 1",
    "C = (1; 45°)",
    "v = C * 2",
    "D = 2 C",
    "E = C / 2",
    "F = sqrt(C)",
    "g = C^2",
    "H = C + C",
    "S = C / A",
    "m = C * A",
    "t = Text(A)",
    "u = Text(B)",
    "w = Text(C)",
    "xt = Text(F)",
    "yt = Text(S)",
], [mv("A", 2, 1), mv("C", -1, 0)])

# == ComplexRoot

cases.case("roots", [
    "f(x) = x^2 + 1",
    "ra = ComplexRoot(f)",
    "t = Text(ra_{1})",
    "u = Text(ra_{2})",
    "a = x(ra_{1})",
    "b = y(ra_{2})",
    "g(x) = x^2 - 2x + 5",
    "rb = ComplexRoot(g)",
    "w = Text(rb_{1})",
    "h(x) = x^3 - 1",
    "rc = ComplexRoot(h)",
], [])

# == redefinitions, deletion, files

cases.case("redefine", [
    "A = 1 + 2i",
    "B = A + 1",
    "t = Text(A)",
    "u = Text(B)",
    "v = FormulaText(A)",
], [
    {"action": "redefine", "line": "A = (5, 6)"},
    {"action": "redefine", "line": "A = 3 + 4i"},
    {"action": "undo"},
    {"action": "redo"},
])

cases.case("redefinecartesian", [
    "A = (5, 6)",
    "t = Text(A)",
    "B = A + 1",
    "u = Text(B)",
], [
    {"action": "redefine", "line": "A = 1 + 2i"},
    {"action": "redefine", "line": "B = A / A"},
    {"action": "undo"},
])

cases.case("delete", [
    "A = 1 + 2i",
    "B = A + 1",
    "t = Text(B)",
    "C = (1, 2)",
    "D = C + A",
], [
    {"action": "delete", "label": "t"},
    {"action": "delete", "label": "A"},
])

# A file keeps the coordinate styles: the reference reads its own XML back,
# the kernel exports its construction and opens it.
cases.case("file", [
    "A = 1 + 2i",
    "B = A + 1",
    "t = Text(B)",
    "C = (1; 30°)",
    "u = Text(C)",
    "v = (2, 1)",
    "w = ToComplex(v)",
    "P = w + A",
    "s = Text(P)",
    "l = {A, B, C}",
    "m = Text(l)",
    "D = ToPolar(A)",
    "xt = Text(D)",
], [
    {"action": "reload_ggb"},
    mv("A", 3, 4),
    {"action": "undo"},
    {"action": "redo"},
    {"action": "reload_ggb"},
])

# == what the reference refuses

cases.case("reject", [
    "l = {1, 2}",
    "A = (1, 2)",
    "v = (3, 4)",
    "W = 1 + 2i",
    "n1 = A ⊗ v",
    "m1 = W ⊗ A",
], [
    {"action": "reject", "line": "b = l^i", "error": "illegal exponent"},
    {"action": "reject", "line": "d = l * A", "error": "illegal multiplication"},
    {"action": "reject", "line": "f = l * v", "error": "illegal multiplication"},
    {"action": "reject", "line": "h = l / v", "error": "illegal division"},
    {"action": "reject", "line": "k = l ^ A", "error": "illegal exponent"},
    {"action": "reject", "line": "m = A < 2", "error": "only numbers can be ordered"},
    {"action": "reject", "line": "n = sgn(W)", "error": "this function needs a number"},
    {"action": "reject", "line": "p = l * i", "error": "illegal multiplication"},
    {"action": "reject", "line": "q = {1, 2} ^ i", "error": "illegal exponent"},
    {"action": "reject", "line": "r = W && true", "error": "a logical operator needs two booleans"},
])

cases.write()
