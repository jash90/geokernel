#!/usr/bin/env python3
"""Record repeated assignments and the effects on their dependents."""

from caselib import Cases, mv, setn

cases = Cases("redefine")
cases.topic("assignment")

def redefine(line):
    return {"action": "redefine", "line": line}


cases.case("assignment", ["a = 1", "A = (1, 1 / a)"], [redefine("a = 0"), setn("a", 1)])
cases.case("assignment", ["a = 1", "A = (1, 1 / a)"],
           [redefine("a = 0"), redefine("a = 2"), setn("a", 0), setn("a", 1)])
cases.case("assignment", ["a = 1", "A = (1, 1 / a)"], [redefine("a = ?"), setn("a", 1)])
cases.case("assignment", ["a = 1", "A = (1, 1 / a)"], [redefine("a = ?"), redefine("a = 2")])
cases.case("assignment", ["a = 1", "f(x) = 3 a", "l = {f}"], [redefine("a = 2")])
cases.case("assignment", ["seqa = 2 (1..5)"], [redefine("seqa = (1..3) + 3")])
cases.case("assignment", ["la = {1}", "lb = {2}", "lc = la"], [redefine("lc = lb")])
cases.case("assignment", ["f(x) = x (2 x - 2)", "b = IsFactored(f)"], [redefine("f(x) = x (x - 1)")])
cases.case("assignment", ["r = 2", "a = 3", "b = a^2"], [redefine("a = 1 / r"), setn("r", 0), setn("r", 4)])
cases.case("assignment", ["A = (1, 1)", "B = 2 A"], [redefine("A = (3, 2)"), mv("A", -2, 4)])
cases.case("assignment", ["A = (1, 1)"], [redefine("A = Point(xAxis)"), mv("A", 5, 2)])
cases.case("assignment", ["a = 2"], [redefine("a = {1, 2}")])
cases.case("assignment", ["A = (1, 2)"], [redefine("A = 6")])
cases.case("assignment", ["r = 1", "a = 2", "b = a + 1"],
           [redefine("a = r + 2"), {"action": "reject", "line": "a = b + 1"}, setn("r", 3)])
cases.case("assignment", ["A = (1, 2)", "B = 2 A", "n = 2"],
           [redefine("A = (1 + n, 1 / n)"), setn("n", 0), setn("n", 4)])
cases.case("assignment", ["a = 1", "b = a + 1", "n = 2", "d = n + b"],
           [redefine("a = 2 n"), {"action": "reject", "line": "a = d"}, setn("n", 4)])

for starting, replacement in (("Point(c)", "(1, 1)"), ("(1, 1)", "Point(c)")):
    cases.case("intersection", [
        "O = (0, 0)", "c = Circle(O, 2)", f"A = {starting}", "B = (5, 0)",
        "l = Line(A, B)", "X = Intersect(l, c, 1)", "Y = Intersect(l, c, 2)",
    ], [redefine(f"A = {replacement}"), mv("B", 4, 6), mv("B", 5, 0)])

cases.case("order", [
    "O = (0, 0)", "c = Circle(O, 2)", "A = Point(c)", "B = Point(c, 0.25)",
    "t = 0", "l = Line(A, B)", "X = Intersect(l, c, 1)", "Y = Intersect(l, c, 2)",
], [redefine("A = Point(c, t)"), setn("t", 0.25), setn("t", 0),
    mv("O", 2, 1), mv("O", 0, 0)])
cases.case("order", [
    "O = (0, 0)", "c = Circle(O, 2)", "A = Point(c)", "B = (5, 0)",
    "l = Line(A, B)", "X = Intersect(l, c, 1)",
], [redefine("A = (1, 1)"), mv("B", 1, 1), mv("B", 5, 0)])
cases.case("tangent", [
    "O = (0, 0)", "c = Circle(O, 2)", "A = Point(c)", "l = Tangent(A, c)",
    "X = Intersect(l, c, 1)",
], [redefine("A = (5, 1)"), mv("A", 1, 1), mv("A", 5, 1)])
cases.case("circlepair", [
    "O = (0, 0)", "c = Circle(O, 2)", "A = Point(c)", "B = (3, 1)",
    "d = Circle(B, A)", "X = Intersect(c, d, 1)", "Y = Intersect(c, d, 2)",
], [redefine("A = (1, 1)"), redefine("A = Point(c)"), mv("B", 5, 0), mv("B", 3, 1)])

cases.case("assignment", ["a = 1", "b = 2 a"],
           [redefine("a = Slope(y = 2x)")])
cases.case("assignment", ["a_{1} = 2", "b = 2 a_{1}"],
           [redefine("a_1 = 3"), redefine("a_{1} = 5")])
cases.case("deletion", ["X = (1, 1)", "A = (0, 0)", "B = 2 A", "C = (4, 1)"],
           [redefine("A = X + (1, 0)"), {"action": "delete", "label": "X"}])
cases.case("deletion", ["X = (1, 1)", "A = X + (1, 0)", "B = 2 A", "C = (4, 1)"],
           [redefine("A = (0, 0)"), {"action": "delete", "label": "X"}, mv("A", 1, 2)])
cases.case("deletion", ["X = (1, 1)", "A = X + (1, 0)", "B = 2 A", "n = 2"],
           [redefine("A = (n, 1 / n)"), {"action": "delete", "label": "X"},
            setn("n", 0), setn("n", 4)])
cases.case("locus", ["P = Point(xAxis)", "a = 1", "Q = (x(P), a)",
                    "l = Locus(Q, P)", "b = 2"],
           [redefine("Q = (x(P), 1 / b)"), setn("b", 0), setn("b", 4)])

typed_again = {"action": "run", "line": "e: x^2 + k y^2 = 5"}
cases.case("conic", ["k = 2", "e: x^2 + k y^2 = 4"],
           [typed_again, setn("k", 1), setn("k", 0), setn("k", -1)])
cases.case("conic", ["k = 2", "e: x^2 + k y^2 = 4"],
           [typed_again, {"action": "add", "line": "A = (3, 2)"}, redefine("k = x(A)"),
            mv("A", 1, 2)])

# A slider listens to its ends (`GeoNumeric.minMaxListeners`), they are no
# parents of it.
cases.case("slider", ["k = 2", "m = 1.5", "u = 0°", "w = 0°"],
           [redefine("w = Slider(u, k)"), redefine("w = Slider(u, m)"),
            setn("w", 1), setn("k", 0.25), setn("m", 0.5)])
cases.case("slider", ["k = 2", "u = 0", "w = Slider(u, k)", "d = 2 w"],
           [redefine("w = 2 u"), setn("k", 0.25), setn("u", 1)])
cases.case("slider", ["s = Slider(0, 3)", "w = Slider(0, s)", "Q = (w, 1)"],
           [{"action": "reject", "line": "L = Locus(Q, s)"}])
cases.case("slider", ["c: x^2 + y^2 = 4", "P = Point(c)", "v = x(P)", "u = 0°", "w = 0°",
                      "Q = (w, 1)"],
           [redefine("w = Slider(u, v)"), {"action": "reject", "line": "L = Locus(Q, P)"}])


# A deletion of the object at an end leaves the slider and what reads it.
def act(kind, label):
    return {"action": kind, "label": label}


def run(line):
    return {"action": "run", "line": line}


UNDO, REDO, REOPEN = ({"action": kind} for kind in ("undo", "redo", "reload_ggb"))
INTERVAL = {**act("look", "w"), "fields": ["interval"]}
PUSHED = [run("SetValue(w, 5)"), run("SetValue(w, -5)")]
# The sliders are typed, for a script line makes no angle slider here.
for zero, unit in (("0", ""), ("0°", "°")):
    def slider(end, value=1, low=zero):
        return [run(f"w = Slider({low}, {end}, 0.1)"), run("d = 2 w"), setn("w", value)]

    cases.case("sliderend", ["k = 2"],
               [*slider("k"), act("delete", "k"), INTERVAL, *PUSHED, REOPEN, INTERVAL, *PUSHED])
    cases.case("sliderend", [f"l = {zero}", "k = 2"],
               [*slider("k", low="l"), act("delete", "k"), INTERVAL, setn("l", 0.5), INTERVAL,
                act("delete", "l"), INTERVAL, *PUSHED, REOPEN, INTERVAL])
    cases.case("sliderend", ["k = 2"],
               [*slider("2 k", 3), run("Delete(k)"), INTERVAL, *PUSHED, REOPEN, INTERVAL])
    cases.case("sliderend", ["A = (2, 0)", "k = x(A)", "s = k + 1"],
               [*slider("s"), act("delete", "A"), INTERVAL, *PUSHED])
    cases.case("sliderend", ["L = {1, 2, 3}"],
               [*slider("Length(L)"), act("delete", "L"), INTERVAL, *PUSHED])
    cases.case("sliderend", ["k = 2", "b = 2 k"],
               [*slider("b", 3), act("delete", "b"), INTERVAL, setn("k", 1), INTERVAL])
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), act("delete", "k"), UNDO, INTERVAL, setn("k", 0.5), INTERVAL,
                UNDO, REDO, INTERVAL, UNDO, UNDO, REDO, REDO, INTERVAL])
    cases.case("sliderend", [f"l = {zero}", "k = 2"],
               [*slider("k", low="l"), REOPEN, act("delete", "k"), INTERVAL, REOPEN,
                act("delete", "l"), INTERVAL, *PUSHED])
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), act("delete", "k"), {"action": "add", "line": "k = 5"}, INTERVAL,
                setn("k", 0.5), INTERVAL])
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), run("k = ?"), act("delete", "k"), run("SetValue(w, 5)")])
    cases.case("sliderend", [f"w = 2{unit}", "b = w + 1"],
               [run(f"w = Slider({zero}, b, 0.1)"), run("d = 2 w"), act("delete", "b"), INTERVAL,
                run("SetValue(w, 9)")])
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), run(f"w = 1.5{unit}"), act("delete", "k"), INTERVAL, *PUSHED])
    cases.case("sliderend", ["A1 = 2"], [*slider("A1"), act("delete", "A1"), INTERVAL, *PUSHED])
    cases.case("sliderend", ["s = 0.5"],
               [run(f"w = Slider({zero}, 5, s, 6 s)"), run("d = 2 w"), setn("w", 1),
                act("delete", "s"), INTERVAL, *PUSHED])
    # A slider that has no value when an end goes stays without one, and the
    # next number is cut at the end that is left.
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), run("k = -1"), run("k = ?"), act("delete", "k"), UNDO, REDO, *PUSHED])
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), run("w = ?"), run("k = ?"), act("delete", "k"), *PUSHED])
    cases.case("sliderend", ["k = 2"],
               [*slider("k"), run("k = ?"), run("w = 9"), run("k = 4"), INTERVAL, *PUSHED])
    # Ends that are read before the slider is there.
    cases.case("sliderend", ["A = (3, 4)"],
               [*slider("Distance(A, (0, 0))", 2), INTERVAL, REOPEN, INTERVAL, mv("A", 6, 8),
                INTERVAL, act("delete", "A"), INTERVAL, run("SetValue(w, 99)")])
    cases.case("sliderend", ["w1 = 8"],
               [*slider("w12"), INTERVAL, REOPEN, INTERVAL, run("w1 = 1"), INTERVAL, *PUSHED])

# Without the object its name reads otherwise: `s12` as `s1 2`, `e` as Euler's
# number. What was typed before the object did not read it and stays.
cases.case("deletion", ["s1 = 5"],
           [run("P = (s12, 4)"), run("s12 = 7"), run("Q = (s12, 4)"), run("n = 2s12 + s12²"),
            run('t = "s12"'), act("delete", "s12"), UNDO, REDO, run("s1 = 1"), REOPEN])
cases.case("deletion", ["A = (1, 1)"],
           [run("f(x) = e^x"), run("e = 5"), run("P = (e, 1)"), run("g(x) = e^x + 1"),
            act("delete", "e"), UNDO, REDO, REOPEN])
INTERVALS = [INTERVAL, {**INTERVAL, "label": "v"}]
cases.case("sliderend", ["s1 = 5"],
           [run("w = Slider(0, s12, 0.1)"), run("s12 = 7"), run("v = Slider(0, s12, 0.1)"),
            act("delete", "s12"), *INTERVALS, run("s1 = 1"), *INTERVALS, REOPEN, *INTERVALS])
# A file keeps a slider whose ends are reversed, without a value: also one that
# was set, so the second case cannot end with a reopening (the values differ).
cases.case("sliderend", ["q = 0°"],
           [run("w = Slider(3, q, 0.1)"), run("d = 2 w"), INTERVAL, REOPEN, INTERVAL,
            run("q = 200°"), INTERVAL])
cases.case("sliderend", ["k = 2"],
           [run("w = Slider(7, 4, 0.1)"), run("d = 2 w"), run("SetValue(w, 1)"), INTERVAL])
# An angle keeps its value when a slider is typed over it, between the new ends.
cases.case("sliderend", ["w = 30°", "m = 2"],
           [run("w = Slider(0°, m, 0.1)"), run("d = 2 w"), INTERVAL, setn("m", 0.25), INTERVAL])
cases.case("sliderend", ["w = 60°", "d = 2 w"],
           [run("w = Slider(0°, 90°, 0.1)"), INTERVAL, run("w = Slider(10°, 30°, 0.1)"), INTERVAL,
            run("w = Slider(70°, 80°, 0.1)"), INTERVAL, UNDO, INTERVAL, REDO, INTERVAL])
# An end that is an angle makes an angle slider.
cases.case("sliderend", ["A = (1, 1)"],
           [run("w = Slider(0, Angle((1, 0), (0, 0), (0, 1)), 0.1)"), run("d = 2 w"),
            setn("w", 1), INTERVAL, REOPEN, INTERVAL, *PUSHED])
# A number typed over a slider goes with it, and one that reversed ends cut
# stays when an end goes. An undo reads the number over an angle as a number.
for zero, undone in (("0", [UNDO, REDO]), ("0°", [])):
    typed = run(f"w = Slider({zero}, k, 0.1)")
    cases.case("sliderend", ["k = 2"], [typed, run("w = 0.5"), act("delete", "w"), *undone])
    cases.case("sliderend", ["k = 2"],
               [typed, run("k = -1"), run("w = 3"), INTERVAL, act("delete", "k"), INTERVAL,
                *PUSHED])
cases.write()
