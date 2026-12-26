"""Texts entered in input boxes with the plain and with the symbolic editor."""

from caselib import Cases, setn
from scriptlib import run

cases = Cases("inputtext")


def mode(box, symbolic):
    return {"action": "symbolic_input", "label": box, "on": symbolic}


def enter(box, text):
    return run('SetValue(%s, "%s")' % (box, text))


def case(topic, script, steps):
    cases.case(topic, script, steps)
    cases.cases[-1]["track_live_labels"] = True


def both(topic, script, linked, texts):
    """The texts go to a plain box and, in a second case, to a symbolic one."""
    for box, name in (("p", "plain"), ("s", "symbolic")):
        case(topic + name, script, [
            run("p = InputBox(%s)" % linked), mode("p", False),
            run("s = InputBox(%s)" % linked), mode("s", True),
        ] + [enter(box, text) for text in texts])


def between(value, texts):
    """Each text follows a plain value, so that it starts from a free object."""
    return [entry for text in texts for entry in (text, value)]


NUMBER = ["b = 2", "A = (0, 0)", "B = (3, 4)", "a = 5"]
both("number", NUMBER + ["r = a + 1"], "a", [
    "1/2", "2pi", "b + 1", "0.123456789", "Distance(A, B)", "a + 1", "2 +", "4", "a b", "true",
    "30°", "1000000", "Length({1,2,3})", "1,5", "9"])
both("dependent", ["b = 2", "a = 3b", "r = a + 1"], "a", [
    "b + 1", "7", "b^2", "zz", "b / 3", "x = 2", "r + 1", "8"])
both("slider", ["b = 2", "a = Slider(0, 8, 0.5)", "r = a + 1"], "a", [
    "1/2", "2pi", "b + 1", "3", "1 2", "a + 1", "2 +", "4", "sin(1)", "If(b > 1, 2, 3)",
    "Midpoint((0,0),(1,1))", "zz", "(1, 2)", "5", "c = 7", "a = 6", "x", "", "30°", "?"])
both("ends", ["b = 2", "a = Slider(0, 8)", "r = a + 1"], "a", [
    "100", "-7", "3", "b + 7", "b - 3", "2 +", "20"])
both("ends", ["b = 2", "a = Slider(0, 8)", "r = a + 1"], "a", ["2 +", "20", "a + 6", "?", "-1"])
both("angle", ["b = 2", "a = 30°", "r = 2a"], "a", [
    "45°", "b", "20°+b°", "2 +", "60°", "(1,2)", "Angle((1,0),(0,0),(0,1))"])
both("degrees", ["b = 2", "d = 30°", "a = 5"], "a",
     between("3", ["b°", "d", "2d", "d + 1"]))
both("boolean", ["b = 2", "a = true", "r = !a"], "a", [
    "false", "true", "b > 3", "b > 1", "1", "xx", "true"])
both("boolean", ["b = 2", "a = true", "f(x) = x"], "a", between("true", [
    "b == 2", "!true", "IsDefined(b)", "b", "a && b > 5", "true && b > 1"]) + [""])
both("text", ["b = 2", 'a = "one"', 'r = a + "!"'], "a", [
    "two", "3 \u2212 4", "", "?", "a + 1", "1 2"])
both("text", ["b = 2", 'a = "one" + b', 'r = a + "!"'], "a", ["two", "three"])
both("point", ["b = 2", "A = (0, 0)", "B = (3, 4)", "P = (1, 2)", "r = Segment(A, P)"], "P", [
    "(3, 4)", "(1/2, b)", "A + (1, 1)", "Midpoint(A, B)", "(5; 45°)", "(1, ", "(2, 2)",
    "B = (7, 7)", "Q", "2B", "7", "P + (1, 1)", "(b, 1)", "(3, 3)"])
both("point", ["b = 2", "A = (3, 4)", "P = (1, 2)", "l = {(1, 1), (2, 2)}"], "P",
     between("(1, 1)", [
         "(Sum({1, 2}), 1)", "l(1)", "(x(A), 1)", "A", "(1; 2)", "If(b > 1, A, (0, 0))",
         "(1, 2, 3)", "P = (2, 5)", "(1.5, 2,5)"]))
both("point", ["b = 2", "f(x) = x^2", "P = (1, 2)", "g: y = x"], "P", [
    "2P", "P + (1, b)", "(1, 1)", "b P", "(3, 3)"])
both("onpath", ["c = Circle((0, 0), 2)", "P = Point(c)", "r = 2P"], "P", [
    "(3, 0)", "(0, 1/2)", "foo", "(0, 3)", "(1, "])
both("vector", ["A = (0, 0)", "B = (3, 4)", "b = 2", "v = (1, 2)", "r = 2v"], "v", [
    "(3, 4)", "(b, 1/2)", "2v", "B - A", "Vector(A, B)", "(1, ", "(5, 5)", "7"])
both("vector", ["b = 2", "v = (1, 2)"], "v", ["2v", "v + (1, b)", "(1, 1)", "b v", "(3, 3)"])
both("function", ["b = 2", "f(x) = x^2", "r = f(2)"], "f", [
    "x + 1", "b x", "sin(x)", "3", "Derivative(x^3)", "x +", "x^3", "t^2", "y", "f(x) + 1",
    "(1,2)", "f(x) = 2x", "x^2 / 3"])
both("function", ["f(t) = t^2", "r = f(2)"], "f", ["t + 1", "x + 1", "t +", "2t"])
both("function", ["b = 2", "f(x, y) = x y", "r = f(2, 3)"], "f", ["x + y", "x + b", "x +", "3"])
both("function", ["b = 2", "f(x) = x^2", "g(x) = x + 1"], "f", between("x", [
    "g(x) + 1", "g", "g'(x)", "If(x > 1, x, 2)", "If(x > 1, x)", "x > 1", "Sum(g, 1, 3)",
    "x + Sum({1, 2})", "y = 2x", "f: x + 2", "x!"]) + ["?"])
both("list", ["b = 2", "l = {1, 2, 3}", "r = Sum(l)"], "l", [
    "{4, 5}", "{(1, 2)}", "{6}", "{}"])
both("list", ["b = 2", "l = {1, 2}", "k = {3, 4}"], "l",
     between("{1}", ["k", "k + 1", "{k}", "{1, true}"]))
case("listdependent", ["b = 2", "l = {1, 2, 3}", "r = Sum(l)"], [
    run("p = InputBox(l)"), mode("p", False),
    enter("p", "4, 5"), enter("p", "Sequence(3)"), enter("p", "{b, 1/2}"), enter("p", "{1,"),
    enter("p", "{6}"), enter("p", "7")])
case("listflat", ["b = 2", "l = {1, 2, 3}", "r = Sum(l)"], [
    run("s = InputBox(l)"), mode("s", True),
    enter("s", "4, 5"), enter("s", "{4, 5}"), enter("s", "b, 3"), enter("s", "Sequence(3)"),
    enter("s", "6")])
case("matrix", ["b = 2", "l = {{1, 2}, {3, 4}}", "r = Determinant(l)"], [
    run("p = InputBox(l)"), mode("p", False), run("s = InputBox(l)"), mode("s", True),
    enter("p", "{{b, 0}, {0, 1/2}}"), enter("p", "{{1,"), enter("p", "{{1, 0}, {0, 1}}")])

COMMANDS = [
    "asin(0.5)", "atan(1)", "lg(100)", "log10(100)", "log2(8)", "ld(8)", "real(2 + 3i)",
    "arcsin(0.5)", "beta(2, 3)", "round(2.55, 1)", "sinx", "Sin(1)", "ln(3)", "2 pi", "3 b",
    "b c", "sqrt(4)", "b(3)", "xx", "NCR(4, 2)", "nCr(4, 2)", "max(1, 2)", "2(b + 1)", "sin b",
    "a b", "a^2"]
both("names", ["b = 2", "c = 3", "bc = 9", "a = 5", "A = (3, 4)"], "a",
     between("1", ["bc", "bb", "cb"] + COMMANDS))
both("names", [
    "bb = 2", "A_1 = (3, 4)", "c_{1} = 7", "alpha = 3", "\u03b1 = 4", "k_{12} = 5", "d_2 = 9",
    "a = 5", "f_1(x) = x^2", "gg(x) = x^2", "h(x) = x", "m'(x) = x"], "a", between("1", [
        "bb", "x(A_1)", "c_1", "c_{1}", "alpha", "\u03b1", "k_{12}", "d_2", "f_1(3)", "gg(3)",
        "h(3)", "m'(3)", "bb + 1", "sin(bb)", "ab", "2bb", "a_1"]))
both("names", NUMBER + ["f(x) = x^2", "l = {1, 2}"], "a", between("3", [
    "1 + Distance(A, B)", "Sum(l)", "2 Length(l)", "l(1)", "f(3)", "f'(3)", "x(B)",
    "Element(l, 1)", "Max(1, 2)", "floor(2.5)", "nroot(8, 3)", "1 + If(b > 1, 2, 3)", "abs(-2)",
    "Integral(f, 0, 1)", "A B", "b!", "log(2, 8)", "Mod(5, 3)", "gcd(4, 6)",
    "BinomialCoefficient(4, 2)", "nPr(4,2)", "e", "i", "4 = 4", "a := 4", "a: 4", "{4}",
    "a(2)"]))

case("twoboxes", ["b = 2", "a = 5", "r = a + 1"], [
    run("p = InputBox(a)"), run("q = InputBox(a)"), mode("p", False), mode("q", False),
    enter("p", "2 +"), enter("q", "3 +"), enter("q", "4"), enter("p", "zz"),
    run("SetValue(a, 9)")])
case("order", ["a = 5", "b = 2", "c = a + b", "r = a + 1"], [
    run("p = InputBox(a)"), mode("p", False),
    enter("p", "b + 1"), enter("p", "c"), enter("p", "r"), enter("p", "3")])
case("fixed", ["a = 5"], [
    run("p = InputBox(a)"), mode("p", False), run("SetFixed(a, true)"),
    enter("p", "7"), enter("p", "2 +")])
both("undodependent", ["b = 2", "a = 5", "r = a + 1"], "a", ["b + 1", "2 +"])

# what a box shows of a dependent object
both("shown", ["b = 2", "a = 3b", "c = Slope(Line((0, 0), (1, 2)))"], "a", ["b - 5"])
both("shown", ["b = 2", "c = b + 0.123456789"], "c", [
    "b + 0.123456789", "0.123456789 b", "1000000.123456 b"])
both("shown", ["b = 2", "P = (1.123456789, 2)"], "P", [
    "(b, 1.123456789)", "(1/3, 1.123456789)", "(1.123456789, 2)"])
both("shown", ["b = 2", "a = 30.123456°"], "a", ["20.123456°", "b 1.123456°"])
case("shownkinds", [
    "b = 2", "A = (0, 0)", "B = (3, 4)", "a = b + 1", "c = Distance(A, B)", "d = 1 / b",
    "g = b > 1", "P = (b, 1)", "Q = Midpoint(A, B)", "v = Vector(A, B)", "h: y = b x",
    "l = {b, 2}", "f(x) = b x"],
    [step for i, linked in enumerate("acdgPQvhlf")
     for step in (run("p%d = InputBox(%s)" % (i, linked)), mode("p%d" % i, False))]
    + [setn("b", 0), setn("b", 3)])

both("line", ["b = 2", "g: y = 2x + 1", "A = Point(g)"], "g", ["y = 3x - 1", "x = 3"])
both("line", ["b = 2", "g: y = 2x + 1", "r = Intersect(g, yAxis)"], "g", [
    "y = 3x - 1", "x = 3", "b x + 1", "y = b x", "Line((0, 0), (1, 1))", "y = 2 +", "y = x",
    "x^2 = y", "x + y"])
both("line", ["b = 2", "A = (0, 0)", "B = (1, 1)", "g = Line(A, B)", "r = Intersect(g, yAxis)"],
     "g", ["y = 3x - 1", "y = 2 +", "y = x + 1", "x = b"])
both("line", ["b = 2", "g: y = 2x + 1", "f(x) = x^2"], "g", between("y = x", [
    "g: y = 3x", "f(x) = 3x", "2x + 3y = 6", "2x + 3y = b", "Tangent((1, 1), f)", "3", "?", ""])
    + ["y = 1,5x"])
both("conic", ["c: x^2 + y^2 = 4", "b = 2", "r = Center(c)"], "c", [
    "x^2 + y^2 = 9", "x^2 / 4 + y^2 = 1", "x^2 + y^2 = b", "y = x^2", "Circle((0, 0), 3)",
    "x^2 +", "(x - 1)^2 + y^2 = 1", "x^2 + y^2"])
case("circle", ["A = (0, 0)", "c = Circle(A, 2)", "r = Center(c)", "P = Point(c)"], [
    run("p = InputBox(c)"), mode("p", False),
    enter("p", "x^2 + y^2 = 9"), enter("p", "(x - 1)^2 + y^2 = 4"),
    enter("p", "x^2 / 4 + y^2 = 1")])
case("circle", ["A = (0, 0)", "c = Circle(A, 2)", "r = Center(c)"], [
    run("p = InputBox(c)"), mode("p", False),
    enter("p", "x^2 +"), enter("p", "x^2 + y^2 = 9")])
both("implicit", ["b = 2", "c: x^3 + y^3 = 1"], "c", [
    "x^3 + y^3 = 2", "x^3 +", "x^3 = y^2", "x^3 + y^3 = b"])


def formula(topic, script, linked, after=()):
    """What a symbolic box shows at rest is what a LaTeX text prints of it."""
    steps = []
    for i, name in enumerate(linked):
        steps += [run("s%d = InputBox(%s)" % (i, name)), mode("s%d" % i, True),
                  run("t%d = LaTeX(s%d)" % (i, i))]
    case(topic, script, steps + list(after))


formula("formulanumber", [
    "b = 2", "a = 5", "c = -3.5", "d = 1/2", "f = b + 1", "g = 3b / 4", "h = 2pi", "k = sqrt(b)",
    "m = 0.123456789", "n = b^2 (b + 1)", "o = 1000000.5"], "acdfghkmno",
    [enter("s0", "2 / 3"), enter("s0", "b^b"), enter("s0", "3 +"), enter("s0", "7"),
     setn("b", 4)])
formula("formulanumber", ["A = (0, 0)", "B = (3, 4)", "c = Distance(A, B)", "d = x(B) + 1",
                          "f = If(d > 1, 2, 3)", "g = ?"], "cdfg")
formula("formulafunction", ["b = 2", "f(x) = x^2 / 3", "g(x) = b x", "h(x) = sin(x)^2",
                            "p(x) = If(x > 1, x, -x)", "q(t) = t + 1"], "fghpq",
        [enter("s0", "x / (x + 1)"), enter("s0", "x^")])
formula("formulafunction", ["f(x, y) = x^2 y"], "f")
formula("formulatext", ["b = 2", 'a = "one"', 'c = "two  words"', 'd = "50% & {x}_1 #$"',
                        'f = "a" + b', 'g = ""', 'h = "ąα"'], "acdfgh",
        [enter("s0", "3 − 4"), enter("s0", "?"), enter("s0", "x^2")])
formula("formulapoint", ["b = 2", "A = (1, 2)", "B = (b, 1/2)", "C = (3; 45°)",
                         "D = Midpoint(A, B)", "E = A + (1, b)"], "ABCDE",
        [enter("s0", "(b, 3)"), enter("s0", "(1, "), enter("s0", "(0.5, 1/4)")])
formula("formulapoint", ["c = Circle((0, 0), 2)", "P = Point(c)", "Q = Intersect(c, xAxis, 1)"],
        "PQ")
formula("formulavector", ["b = 2", "v = (1, 2)", "w = (b, b + 1)", "u = Vector((0, 0), (3, 4))"],
        "vwu", [enter("s0", "(b, 1)")])
case("formulacomplex", ["b = 2"], [run("p = 1 + 2i"), run("q = b + i")] + [
    step for name in "pq" for step in (
        run("s%s = InputBox(%s)" % (name, name)), mode("s" + name, True),
        run("t%s = LaTeX(s%s)" % (name, name)))])
formula("formulalist", ["b = 2", "l = {1, 2, 3}", "n = {}", "o = {(1, 2), (b, 3)}",
                        "q = Sequence(k, k, 1, 3)", "r = {b, 3}"], "lnoqr")
formula("formulalist", ["b = 2", "l = {b + 1, 2}", "m = {-1, 2.5, 12}"], "lm")
formula("formulalist", ["b = 2", "l = {1, 2, 3}", "m = {b, 1/2}"], "lm", [enter("s0", "{4, b}")])
formula("formulamatrix", ["b = 2", "m = {{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}",
                          "n = {{b, 1/2}, {0, b + 1}}", "o = m + m", "p = {{1, 2}, {3}}"], "mnop")
formula("formulacells", [
    "b = 2", "m = {{-1, 12}, {2.5, 2b}}", "v = (-1, 12.5)", "w = (2b - 1, b / 3)",
    "A = (-1, 12.5)", "B = (2b - 1, b / 3)"], "mvwAB")
formula("formulacells", [
    "b = 2", "m = {{sqrt(b), b^2}, {2pi, sin(b)}}", "v = (b^2, sqrt(b))", "w = (sin(b), 2pi)",
    "A = (b^2, sqrt(b))", "B = (sin(b), 2pi)", "C = ((b + 1) / 2, 3 (b + 1))",
    "D = (b + 1 / b, b^(b + 1))"], "mvwABCD")
formula("formulaline", ["b = 2", "g: y = 2x + 1", "h: y = b x", "k: 2x + 3y = 6", "m: x = 3",
                        "n = Line((0, 0), (1, 1))"], "ghkmn",
        [enter("s0", "x + y = b")])
formula("formulaconic", ["b = 2", "c: x^2 + y^2 = 4", "d: x^2 / 4 + y^2 = 1", "k: y = x^2",
                         "m = Circle((0, 0), 3)", "n: x^2 + b y^2 = 1"], "cdkmn")
formula("formulaimplicit", ["b = 2", "c: x^3 + y^3 = 1", "d: x^3 + b y^3 = x y"], "cd")
formula("formulaangle", ["b = 2", "a = 30°", "c = b°",
                         "d = Angle((1, 0), (0, 0), (0, 1))", "f = 2a"], "acdf",
        [enter("s0", "45°")])
formula("formulaboolean", ["b = 2", "a = true", "c = b > 1", "d = !a", "f = a && c"], "acdf",
        [enter("s0", "b == 3")])
formula("formulaempty", ["a = 5"], [""])


if __name__ == "__main__":
    cases.write()
