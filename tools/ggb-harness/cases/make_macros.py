#!/usr/bin/env python3.12
"""Writes the cases of the custom tools probe (macros/inputs.json)."""

import json
from pathlib import Path

CASES = []


def tool(name, build, inputs, outputs, **more):
    return {"name": name, "build": build, "inputs": inputs, "outputs": outputs, **more}


def case(name, tools, script, *steps, **more):
    CASES.append({"id": f"macro-{name}", "tools": tools, "script": script,
                  "steps": [list(step) for step in steps], **more})


AB = ["A = (0, 0)", "B = (4, 2)"]
MID = tool("Mid", AB + ["C = Midpoint(A, B)"], ["A", "B"], ["C"])
PERP = tool("Perp", ["f: y = x + 1", "A = (2, 0)", "g = PerpendicularLine(A, f)"], ["A", "f"], ["g"])
HALF = tool("Half", ["a = 3", "b = a / 2"], ["a"], ["b"])
FOOT = tool("Foot", ["f: y = x + 1", "A = (2, 0)", "g = PerpendicularLine(A, f)", "B = Intersect(f, g)"],
            ["A", "f"], ["B"])

# Every kind of input, and the value the tool copies of it.
case("points", [MID], AB + ["M = Mid(A, B)"], ("move", "A", 2, 2), ("undo",), ("redo",), ("reload",), save=True)
case("auto-label", [MID], AB + ["Mid(A, B)"])
case("anonymous-inputs", [MID], ["M = Mid((1, 1), (3, 5))"], ("reload",))
case("in-expression", [MID], AB + ["P = Mid(A, B) + (1, 0)", "c = Distance(Mid(A, B), B)"], ("move", "A", 2, 2),
     ("reload",))
case("lower-case-name", [MID], AB + ["M = mid(A, B)"])
case("line-of-line", [PERP], ["A = (0, 0)", "h: x + 2y = 3", "p = Perp(A, h)"], ("move", "A", 1, 1), ("reload",))
case("line-of-segment", [FOOT], ["A = (5, 1)", "s = Segment((0, 0), (2, 0))", "P = Foot(A, s)"],
     ("move", "A", 1, 1))
case("line-of-ray", [FOOT], ["A = (-5, 1)", "s = Ray((0, 0), (2, 0))", "P = Foot(A, s)"], ("move", "A", 1, 1))
case("line-of-axis", [FOOT], ["A = (-5, 1)", "P = Foot(A, xAxis)"], ("move", "A", 1, 1))
SEG = tool("Seg", ["A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)", "M = Midpoint(s)", "l = Length(s)"],
           ["s"], ["M", "l"])
case("segment", [SEG], ["P = (1, 1)", "Q = (3, 5)", "t = Segment(P, Q)", "Seg(t)"], ("move", "P", 3, 1),
     ("reload",))
case("segment-auto", [SEG], ["t = Segment((1, 1), (3, 5))", "Seg(t)"])
case("segment-of-line", [SEG], ["t: y = x", "Seg(t)"])
SEGENDS = tool("SegEnds", ["A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)", "c = Circle(A, B)"],
               ["s"], ["c"])
case("segment-ends", [SEGENDS], ["t = Segment((1, 1), (3, 5))", "c = SegEnds(t)"], ("reload",))
RAYT = tool("RayT", ["A = (0, 0)", "B = (4, 0)", "r = Ray(A, B)", "P = Point(r, 0.25)", "c = Circle(A, 2)",
                     "I = Intersect(r, c)"], ["r"], ["I"])
case("ray", [RAYT], ["r = Ray((1, 1), (3, 5))", "X = RayT(r)"], ("reload",))
case("number", [HALF], ["n = 5", "m = Half(n)"], ("set", "n", 7), ("undefine", "n"), ("set", "n", 1), ("reload",))
case("number-of-angle", [HALF], ["m = Half(30°)"])
case("number-of-text", [HALF], ['m = Half("a")'])
case("number-of-segment", [HALF], ["t = Segment((0, 0), (3, 4))", "m = Half(t)"])
case("number-of-boolean", [HALF], ["m = Half(true)"])
ANG = tool("Ang", ["a = 30°", "b = 2 a"], ["a"], ["b"])
case("angle", [ANG], ["t = 100°", "u = Ang(t)"], ("set", "t", 3.5), ("reload",))
case("angle-of-number", [ANG], ["u = Ang(1)"])
ANGOUT = tool("AngOut", ["A = (1, 0)", "B = (0, 0)", "C = (0, 1)", "α = Angle(A, B, C)"], ["A", "B", "C"], ["α"])
case("angle-output", [ANGOUT], ["A = (1, 0)", "B = (0, 0)", "C = (0, 1)", "AngOut(A, B, C)", "AngOut(C, B, A)"],
     ("move", "A", 1, 1), ("reload",))
VEC = tool("Vec", ["A = (1, 1)", "u = (2, 1)", "v: (2, 1)", "B = A + 2 v"], ["A", "v"], ["B"])
VECT = tool("VecT", ["A = (0, 0)", "B = (2, 1)", "v = Vector(A, B)", "w = 2 v", "n = Length(v)"], ["v"], ["w", "n"])
case("vector", [VECT], ["v = (3, 4)", "u = Vector((1, 1), (2, 3))", "VecT(u)"], ("reload",))
case("vector-of-point", [VECT], ["P = (3, 4)", "VecT(P)"])
CIRC = tool("Circ", ["A = (0, 0)", "c = Circle(A, 2)", "M = Center(c)", "r = Radius(c)"], ["c"], ["M", "r"])
case("conic-circle", [CIRC], ["P = (1, 2)", "d = Circle(P, 3)", "Circ(d)"], ("move", "P", 0, 0), ("reload",))
case("conic-ellipse", [CIRC], ["e: x^2 / 4 + y^2 / 9 = 1", "Circ(e)"])
case("conic-arc", [CIRC], ["k = CircularArc((0, 0), (2, 0), (0, 2))", "Circ(k)"])
ARC = tool("Arc", ["k = CircularArc((0, 0), (2, 0), (0, 2))", "l = Length(k)", "M = Midpoint(k)"], ["k"], ["l"])
case("arc", [ARC], ["k = CircularSector((1, 0), (3, 0), (0, 2))", "l = Arc(k)"])
case("arc-of-circle", [ARC], ["k = Circle((1, 0), 2)", "l = Arc(k)"])
FUN = tool("Fun", ["f(x) = x^2", "g(x) = f(x) + 1", "d(x) = f(2 x)"], ["f"], ["g", "d"])
case("function", [FUN], ["a = 2", "h(x) = sin(a x)", "Fun(h)"], ("set", "a", 3), ("reload",))
case("function-of-line", [FUN], ["l: y = 2x + 1", "Fun(l)"])
case("function-restricted", [FUN], ["h(x) = If(0 < x < 2, x^2)", "Fun(h)"])
FUNPT = tool("FunPt", ["f(x) = x^2", "a = 1", "A = (a, f(a))", "t = Tangent(A, f)"], ["f", "a"], ["A", "t"])
case("function-number", [FUNPT], ["h(x) = x^3", "n = 2", "FunPt(h, n)"], ("set", "n", -1), ("reload",))
NVAR = tool("Nvar", ["f(x, y) = x y", "a = f(2, 3)"], ["f"], ["a"])
case("function-nvar", [NVAR], ["g(x, y) = x + 2 y", "b = Nvar(g)"], ("reload",))
CURVE = tool("Curv", ["c = Curve(cos(t), sin(t), t, 0, pi)", "P = c(1)", "l = Length(c, 0, 1)"], ["c"], ["l"])
case("curve", [CURVE], ["d = Curve(t, t^2, t, 0, 2)", "m = Curv(d)"], ("reload",))
CURVEPT = tool("CurvPt", ["c = Curve(cos(t), sin(t), t, 0, pi)", "P = c(1)"], ["c"], ["P"])
case("curve-point", [CURVEPT], ["d = Curve(t, t^2, t, 0, 2)", "P = CurvPt(d)"], ("reload",))
LIST = tool("Lst", ["l = {1, 2, 3}", "s = Sum(l)", "m = 2 l", "e = Element(l, 2)"], ["l"], ["s", "m", "e"])
case("list", [LIST], ["k = {4, 5, 6, 7}", "Lst(k)"], ("run", "k = {1, 1}"), ("reload",))
case("list-of-points", [LIST], ["k = {(1, 2), (3, 4)}", "Lst(k)"])
POLY = tool("Poly", ["A = (0, 0)", "B = (4, 0)", "C = (0, 3)", "p = Polygon(A, B, C)", "n = Area(p)",
                     "G = Centroid(p)"], ["p"], ["n", "G"])
case("polygon", [POLY], ["q = Polygon((0, 0), (2, 0), (2, 2), (0, 2))", "Poly(q)"], ("reload",))
PTRI = tool("Ptri", ["A = (0, 0)", "B = (4, 0)", "C = (0, 3)", "p = Polygon(A, B, C)", "n = Area(p)"],
            ["A", "B", "C"], ["p", "n"])
case("polygon-output", [PTRI], ["A = (1, 0)", "B = (4, 1)", "C = (0, 3)", "Ptri(A, B, C)"], ("move", "A", 0, 0),
     ("undo",), ("reload",))
case("polygon-named", [PTRI], ["A = (1, 0)", "B = (4, 1)", "C = (0, 3)", "t = Ptri(A, B, C)"])
case("polygon-points", [PTRI], ["t = Polygon((1, 0), (4, 1), (0, 3))", "Ptri(t)"], ("reload",))
case("polygon-points-count", [PTRI], ["t = Polygon((1, 0), (4, 1), (0, 3), (0, 0))", "Ptri(t)"])
REG = tool("Reg", AB + ["p = Polygon(A, B, 5)"], ["A", "B"], ["p"])
case("polygon-regular", [REG], ["A = (1, 0)", "B = (2, 1)", "Reg(A, B)"], ("move", "A", 0, 0), ("reload",))
PLINE = tool("Pline", ["A = (0, 0)", "B = (4, 0)", "C = (0, 3)", "p = Polyline(A, B, C)"],
             ["A", "B", "C"], ["p"])
case("polyline-output", [PLINE], ["Pline((0, 0), (1, 1), (2, 0))"])
BOOL = tool("Bool", ["b = true", "c = !b", "n = If(b, 1, 2)"], ["b"], ["c", "n"])
case("boolean", [BOOL], ["d = false", "Bool(d)"], ("run", "d = true"), ("reload",))
TEXT = tool("Txt", ['t = "abc"', 'u = t + "!"', "n = Length(t)"], ["t"], ["u", "n"])
case("text", [TEXT], ['s = "hello"', "Txt(s)"], ("run", 's = "x"'), ("reload",))
LABELT = tool("Lab", AB + ['t = "at " + A', 'u = "name " + Name(A)'], ["A"], ["t", "u"])
case("text-output", [LABELT], ["P = (1, 2)", "Lab(P)"], ("move", "P", 3, 4), ("reload",))
IMPL = tool("Impl", ["c: x^3 + y^3 = 1", "A = (1, 0)", "B = Intersect(c, xAxis, 1)"], ["c"], ["B"])
case("implicit", [IMPL], ["d: x^3 + y^3 = 8", "Impl(d)"])
LOC = tool("Loc", ["A = (0, 0)", "B = (4, 0)", "c = Circle(A, 2)", "P = Point(c)", "M = Midpoint(P, B)",
                   "l = Locus(M, P)"], ["A", "B"], ["l"])
case("locus", [LOC], ["A = (1, 0)", "B = (2, 1)", "l = Loc(A, B)"], ("move", "B", 3, 3), ("reload",))

# The macro construction is one and is kept between runs.
INT = tool("Int", ["A = (0, 0)", "B = (3, 0)", "c = Circle(A, 2)", "d = Circle(B, 2)", "P = Intersect(c, d, 1)"],
           ["A", "B"], ["P"])
case("intersect", [INT], ["A = (0, 0)", "B = (3, 0)", "P = Int(A, B)"], ("move", "B", 9, 0), ("move", "B", 0, 3),
     ("move", "B", -3, 0), ("move", "B", 0, -3), ("reload",))
INT2 = tool("IntTwo", ["f: y = x", "c: x^2 + y^2 = 4", "Intersect(f, c)"], ["f", "c"], ["A", "B"])
case("intersect-both", [INT2], ["g: y = -x", "e = Circle((0, 0), 3)", "IntTwo(g, e)", "X = IntTwo(g, e)"],
     ("reload",))
case("intersect-line-moves", [INT2], ["A = (-5, 0)", "B = (5, 0)", "g = Line(A, B)", "e = Circle((0, 0), 2)",
                                      "IntTwo(g, e)"], ("move", "A", -5, 9), ("move", "A", 5, 9),
     ("move", "A", 5, -5), ("move", "A", -5, -1))
case("two-runs", [INT], ["A = (0, 0)", "B = (3, 0)", "C = (0, 3)", "P = Int(A, B)", "Q = Int(A, C)"],
     ("move", "A", 1, 1), ("move", "B", 9, 9), ("move", "B", 3, 0), ("reload",))
case("undefined-input", [INT], ["A = (?, ?)", "B = (3, 0)", "P = Int(A, B)"], ("move", "A", 0, 0), ("reload",))
case("undefined-number", [HALF], ["n = ?", "m = Half(n)"], ("set", "n", 4))
case("becomes-undefined", [MID], AB + ["M = Mid(A, B)", "N = M + (1, 1)"], ("undefine", "A"), ("move", "A", 1, 1))

# Wrong calls.
case("argument-count", [MID], ["A = (1, 1)", "M = Mid(A)"], ("run", "M = Mid(A, A, A)"), ("run", "M = Mid()"))
case("argument-kind", [MID], ["A = (1, 1)", "M = Mid(A, 3)"], ("run", 'M = Mid(A, "x")'),
     ("run", "M = Mid(A, xAxis)"))

# Names, order, nested tools.
case("shadows-command", [tool("Midpoint", AB + ["C = A + 2 (B - A)"], ["A", "B"], ["C"])],
     AB + ["M = Midpoint(A, B)"], ("reload",))
NEST = tool("Quarter", AB + ["C = Mid(A, B)", "D = Mid(A, C)"], ["A", "B"], ["D"])
case("nested", [MID, NEST], AB + ["Q = Quarter(A, B)"], ("move", "B", 8, 8), ("reload",), save=True)
NEST3 = tool("Eighth", AB + ["C = Quarter(A, B)", "D = Mid(A, C)"], ["A", "B"], ["D"])
case("nested-twice", [MID, NEST, NEST3], AB + ["Q = Eighth(A, B)"], ("move", "B", 8, 8))
case("nested-renamed", [MID, NEST], AB + ["Q = Quarter(A, B)", "M = Mid(A, B)"], ("tool-rename", "Mid", "Centre"),
     ("run", "N = Centre(A, B)"), ("run", "K = Mid(A, B)"), ("reload",), save=True)
case("renamed-taken", [MID, NEST], AB + ["Q = Quarter(A, B)"], ("tool-rename", "Mid", "Quarter"))
case("same-name", [MID, MID, MID], AB + ["M = Mid(A, B)", "N = Mid1(A, B)"], save=True)
case("delete-used", [MID, NEST], AB + ["M = Mid(A, B)"], ("tool-delete", "Mid"), ("delete", "M"),
     ("tool-delete", "Mid"), ("tool-delete", "Quarter"), ("tool-delete", "Mid"))
case("delete-used-once", [MID], AB + ["M = Mid(A, B)"], ("tool-delete", "Mid"), ("delete", "M"),
     ("tool-delete", "Mid"), ("undo",))
case("delete-unused", [MID, HALF], AB + ["M = Mid(A, B)"], ("tool-delete", "Half"), ("undo",), ("reload",))

# The look of the outputs.
case("hidden-output", [tool("Hid", AB + ["C = Midpoint(A, B)", "D = Midpoint(A, C)"], ["A", "B"], ["C", "D"],
                            hide=["C"])], AB + ["Hid(A, B)"])
case("captions", [tool("Cap", AB + ["C = Midpoint(A, B)"], ["A", "B"], ["C"], captions={"C": "the middle"})],
     AB + ["Cap(A, B)", "M = Cap(B, A)"], ("reload",))
case("layers", [MID], AB + ["SetLayer(A, 3)", "M = Mid(A, B)"])
case("style", [tool("Sty", AB + ["C = Midpoint(A, B)", "SetColor(C, \"Red\")", "SetPointSize(C, 8)"], ["A", "B"],
                    ["C"])], AB + ["M = Sty(A, B)"], ("run", "SetPointSize(M, 3)"), ("reload",), save=True)
PATH = tool("OnPath", AB + ["c = Circle(A, B)", "P = Point(c)", "M = Midpoint(A, P)"], ["A", "B"], ["P", "M"])
case("point-on-path", [PATH], AB + ["OnPath(A, B)"], ("move", "A", 1, 1), ("reload",))
REGION = tool("InReg", AB + ["c = Circle(A, B)", "P = PointIn(c)"], ["A", "B"], ["P"])
case("point-in-region", [REGION], AB + ["InReg(A, B)"], ("move", "A", 1, 1))
case("free-in-body", [tool("FreeIn", ["A = (0, 0)", "n = 3", "B = A + (n, 1)"], ["A"], ["B"])],
     ["P = (1, 1)", "Q = FreeIn(P)"], ("reload",))
case("slider-in-body", [tool("Slid", ["A = (0, 0)", "n = Slider(0, 5)", "B = A + (n + 1, 1)"], ["A"], ["B"])],
     ["P = (1, 1)", "Q = Slid(P)"])
case("list-output", [tool("ListOut", AB + ["l = {A, B, Midpoint(A, B)}"], ["A", "B"], ["l"])],
     ["l = ListOut((1, 1), (3, 3))"], ("reload",))
case("sequence-output", [tool("SeqNum", ["a = 1", "l = Sequence(k * a, k, 1, 4)"], ["a"], ["l"])],
     ["n = 3", "l = SeqNum(n)"], ("set", "n", 2), ("reload",))
case("sequence-of-points", [tool("SeqOut", AB + ["l = Sequence(A + k (B - A), k, 1, 4)"], ["A", "B"], ["l"])],
     ["P = (1, 1)", "l = SeqOut(P, (3, 4))"], ("move", "P", 0, 0))
case("sequence-of-runs", [MID], AB + ["l = Sequence(Mid(A, (k, 2)), k, 1, 4)"], ("move", "A", 2, 2), ("reload",))
case("sequence-of-numbers", [HALF], ["l = Sequence(Half(k + 1), k, 1, 4)", "m = Sequence(3 Half(k) + Half(2), k, 1, 4)"])
case("zip-of-runs", [MID], AB + ["l = Zip(Mid(A, P), P, {B, (6, 6)})"], ("move", "A", 2, 2))
case("iteration-of-runs", [HALF], ["l = IterationList(Half(x), x, {8}, 3)", "n = Iteration(Half(x), x, {8}, 3)"])
case("locus-of-runs", [MID], ["c = Circle((0, 0), 2)", "P = Point(c)", "M = Mid(P, (4, 0))", "l = Locus(M, P)"],
     ("reload",))

# Redefining and deleting.
case("redefine", [MID], AB + ["M = Mid(A, B)", "N = M + (1, 1)"], ("run", "M = Mid(A, (0, 8))"), ("undo",),
     ("run", "M = (1, 1)"), ("run", "M = Mid(A, B)"), ("reload",))
case("redefine-one-output", [PTRI], ["A = (1, 0)", "B = (4, 1)", "C = (0, 3)", "t = Ptri(A, B, C)",
                                     "v = 2 t_{2}"], ("run", "t_{1} = 3"), ("run", "t = Ptri(A, B, (9, 9))"))
case("delete-output", [PTRI], ["A = (1, 0)", "B = (4, 1)", "C = (0, 3)", "t = Ptri(A, B, C)", "v = 2 t_{2}"],
     ("delete", "t_{1}"), ("undo",), ("delete", "A"), ("undo",))
case("redefine-input", [MID], AB + ["M = Mid(A, B)"], ("run", "A = Intersect(xAxis, y = x)"), ("undo",))

# What the dialog offers and what can not be made.
case("default-inputs", [tool("Def", AB + ["n = 2", "C = A + n (B - A)"], None, ["C"])], AB + ["P = Def(A, B, 3)"])
case("default-inputs-nested", [tool("Def", AB + ["s = Segment(A, B)", "M = Midpoint(s)", "g = PerpendicularLine(M, s)"],
                                    None, ["g"])], AB + ["Def(A, B)"])
case("not-dependent", [tool("Bad", AB + ["C = (1, 1)", "D = C + (1, 1)", "E = A + B"], ["A", "B"], ["D", "E"])], AB)
case("cuts-between", [tool("Cut", AB + ["C = Midpoint(A, B)", "D = Midpoint(A, C)", "E = Midpoint(D, C)"], ["C", "D"],
                           ["E"])], AB + ["M = Cut(A, B)"])
case("input-not-used", [tool("Extra", AB + ["C = Midpoint(A, B)", "D = C + (1, 0)"], ["A", "C"], ["D"])],
     AB + ["M = Extra(A, B)"])
case("output-cannot-be-free", [tool("Free", AB + ["C = Midpoint(A, B)"], ["A", "B"], ["A", "C"])],
     AB + ["M = Free(A, B)"])
case("help-text", [tool("Helped", AB + ["C = Midpoint(A, B)"], ["A", "B"], ["C"], tool_name="Helped <tool>",
                        help="Two points & more", show=False)], AB + ["M = Helped(A, B)"], ("reload",), save=True)

# The text of ToolImage; its images are the icons of the reference.
case("tool-image", [], ["t = ToolImage(-1)", "a = -1", "s = ToolImage(a, (1, 1))"], ("set", "a", 2),
     ("run", "ToolImage()"), ("run", "ToolImage(\"x\")"), ("run", "ToolImage(-1, 2)"), ("run", "ToolImage(-2)"))

# Properties of the outputs, outputs in cells and the icons of tools as images.
case("condition", [tool("Sty", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "SetConditionToShowObject(C, x(A) < 1)"], ["A", "B"], ["C"])], ["A = (0, 0)", "B = (4, 2)", "M = Sty(A, B)"], ("move", "A", 3, 3), ("run", "N = Sty(B, A)"), ("update",), ("reload",), save=True)
case("condition-false", [tool("Sty", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "SetConditionToShowObject(C, x(A) > 1)"], ["A", "B"], ["C"])], ["A = (0, 0)", "B = (4, 2)", "M = Sty(A, B)"], ("move", "A", 3, 3), ("reload",))
case("condition-of-number", [tool("Sty", ["a = 2", "D = (a, 1)", "SetConditionToShowObject(D, a > 1)"], ["a"], ["D"])], ["n = 0", "P = Sty(n)"], ("set", "n", 5), ("run", "Q = Sty(0)"))
case("condition-of-output", [tool("Sty", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "c = x(C) > 1", "SetConditionToShowObject(C, c)"], ["A", "B"], ["C", "c"])], ["A = (0, 0)", "B = (4, 2)", "Sty(A, B)"], ("move", "B", -9, 0), ("reload",))
case("condition-nested", [tool("Sty", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "SetConditionToShowObject(C, x(A) > 1)"], ["A", "B"], ["C"]), tool("Out", ["A = (0, 0)", "B = (4, 2)", "C = Sty(A, B)"], ["A", "B"], ["C"])], ["A = (0, 0)", "B = (4, 2)", "M = Out(A, B)"], ("reload",))
case("dynamic-color", [tool("Sty", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "SetDynamicColor(C, x(B) / 8, 0.5, 1)"], ["A", "B"], ["C"])], ["A = (0, 0)", "B = (4, 2)", "M = Sty(A, B)"], ("move", "B", 8, 3), ("run", "N = Sty(A, (2, 2))"), ("reload",), save=True)
case("dynamic-color-number", [tool("Sty", ["a = 2", "D = (a, 1)", "SetDynamicColor(D, a / 4, a / 8, 0, 1)"], ["a"], ["D"])], ["n = 1", "P = Sty(n)"], ("set", "n", 3), ("reload",))
case("cell-output", [tool("Mid", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"], ["A", "B"], ["C"])], ["A1 = (0, 0)", "A2 = (4, 2)", "B1 = Mid(A1, A2)"], ("move", "A2", 6, 8), ("run", "C1 = B1 + (1, 1)"), ("reload",), save=True)
case("cell-number", [tool("Plus", ["a = 2", "b = 3", "c = a + b"], ["a", "b"], ["c"])], ["A1 = 1", "A2 = 5", "B1 = Plus(A1, A2)"], ("set", "A2", 7), ("run", "C1 = Plus(B1, A1) + 1"), ("reload",), ("undo",))
case("cell-outputs", [tool("Two", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "D = Midpoint(A, C)"], ["A", "B"], ["C", "D"])], ["A1 = (0, 0)", "A2 = (4, 2)", "B1 = Two(A1, A2)"], ("reload",))
case("cell-outputs-taken", [tool("Two", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "D = Midpoint(A, C)"], ["A", "B"], ["C", "D"])], ["A1 = (0, 0)", "A2 = (4, 2)", "C1 = 7", "B1 = Two(A1, A2)"], ("reload",))
case("cell-outputs-hidden", [tool("Two", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "D = Midpoint(A, C)"], ["A", "B"], ["C", "D"], hide=["D"])], ["A1 = (0, 0)", "A2 = (4, 2)", "B1 = Two(A1, A2)"])
case("cell-list", [tool("Two", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)", "D = Midpoint(A, C)"], ["A", "B"], ["C", "D"])], ["A1 = (0, 0)", "A2 = (4, 2)", "{B1, C3} = Two(A1, A2)"])
case("cell-again", [tool("Mid", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"], ["A", "B"], ["C"])], ["A1 = (0, 0)", "A2 = (4, 2)", "B1 = 7", "B1 = Mid(A1, A2)"], ("run", "B1 = Mid(A1, (8, 8))"), ("run", "B1 = 3"), ("undo",))
case("cell-used", [tool("Plus", ["a = 2", "b = 3", "c = a + b"], ["a", "b"], ["c"])], ["A1 = 1", "B1 = 2", "D1 = B1 + 1", "B1 = Plus(A1, 5)"], ("reload",))
case("cell-blank", [tool("Plus", ["a = 2", "b = 3", "c = a + b"], ["a", "b"], ["c"])], ["A1 = 1", "B1 = Plus(A1, A9)"], ("run", "A9 = 4"))
case("cell-wrong", [tool("Mid", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"], ["A", "B"], ["C"])], ["A1 = 1", "B1 = Mid(A1, A1)"])
case("cell-fixed", [tool("Mid", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"], ["A", "B"], ["C"])], ["A1 = (0, 0)", "A2 = (4, 2)", "B$1 = Mid($A$1, A2)"])
case("tool-image-icon", [], ["A = (1, 2)", "B = (3, 4)", "ToolImage(2)"], ("run", "ToolImage(2, (1, 1))"), ("run", "q = ToolImage(10, A)"), ("run", "ToolImage(10, A, B)"), ("move", "B", 5, 2), ("run", "ToolImage(10.9, A, (9, 9))"), ("run", "ToolImage(999)"), ("run", "ToolImage(100001)"), ("run", "ToolImage(2, q)"), ("run", "ToolImage(2, A, B, A)"), save=True)
case("tool-image-macro", [tool("Mid", ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"], ["A", "B"], ["C"])], ["ToolImage(100001)"])

# A tool of 3.2 or older (`copyCaptions` false) with a condition to show and a
# dynamic colour: `AlgoMacro` copies them when it makes the outputs.
def old_tool(name, style):
    point = lambda label, x, y: (
        f'<expression label="{label}" exp="({x}, {y})" type="point"/>\n'
        f'<element type="point" label="{label}">\n\t<show object="true" label="true"/>\n'
        f'\t<coords x="{x}" y="{y}" z="1"/>\n</element>\n')
    return {"name": name, "xml": (
        f'<macro cmdName="{name}" toolName="{name}" toolHelp="" iconFile="" showInToolBar="true" '
        f'copyCaptions="false">\n\t<macroInput a0="A" a1="B"/>\n\t<macroOutput a0="C"/>\n'
        f'<construction title="" author="" date="">\n' + point("A", 0, 0) + point("B", 4, 2)
        + '<command name="Midpoint">\n\t<input a0="A" a1="B"/>\n\t<output a0="C"/>\n</command>\n'
        f'<element type="point" label="C">\n\t<show object="true" label="true"/>\n{style}'
        '\t<coords x="2" y="1" z="1"/>\n</element>\n</construction>\n</macro>\n')}


OLD_CONDITION = old_tool("Old", '\t<condition showObject="x(A) &lt; 1"/>\n')
OLD_COLOR = old_tool("Old", '\t<objColor r="110" g="109" b="115" alpha="0" dynamicr="x(B) / 8" '
                     'dynamicg="0.5" dynamicb="1" colorSpace="0"/>\n')
case("old-condition", [OLD_CONDITION], AB + ["M = Old(A, B)"], ("move", "A", 3, 3),
     ("run", "N = Old(B, A)"), ("move", "B", -2, 0), ("reload",), save=True)
case("old-condition-false", [OLD_CONDITION], ["A = (2, 0)", "B = (4, 2)", "M = Old(A, B)"],
     ("move", "A", -3, 3), ("reload",))
case("old-dynamic-color", [OLD_COLOR], AB + ["M = Old(A, B)"], ("move", "B", 8, 3),
     ("run", "N = Old(A, (2, 2))"), ("reload",), save=True)

# A locus puts its moving point on the path again, but the tool computes all of
# its algorithms once more. A tool holds only what its outputs need.
MOVING = ["A = (1, 1)", "B = (4, 2)", "f = Hyperbola(A, B, 1)", "P = Point(f, 0.0004)",
          "X = (x(P) + 1, y(P))", "L = Locus(X, P)", "Q = Point(L, 0.3)",
          "Y = (x(P) + 2, 1)"]
for name, outputs in (("point", ["P", "Q"]), ("reader", ["Q", "Y"])):
    case(f"locus-driver-{name}", [tool("Moving", MOVING, ["A", "B"], outputs)],
         ["C = (1, 1)", "D = (4, 2)", "Moving(C, D)"], ("move", "C", 0.5, 1.25), ("move", "C", 1, 1),
         ("undo",), ("redo",), ("reload",), save=True)

OUT = Path(__file__).parent / "macros" / "inputs.json"
OUT.parent.mkdir(exist_ok=True)
OUT.write_text(json.dumps(CASES, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
