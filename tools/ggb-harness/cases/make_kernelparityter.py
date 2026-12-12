"""Kernel parity, third part: `Sequence` and `Zip` of polygons, polylines,
arcs and sectors, list calls of three levels, elements of lists of
geometric objects, `IndexOf` of every kind of object, `Min`/`Max` of a
named interval and `ParseToNumber`/`ParseToFunction` of one argument.
"""

from caselib import Cases, mv, setn

cases = Cases("kernelparityter")

RELOAD = {"action": "reload_ggb"}


def run(line):
    return {"action": "run", "line": line}


def add(line):
    return {"action": "add", "line": line}


# == sequences and zips of polygons, polylines, arcs and sectors

# A polygon per value of the variable, and the area of one element.
cases.case("polygonwalks", [
    "A = (0, 0)",
    "B = (4, 0)",
    "s = Sequence(Polygon(A, B, (k, 3)), k, 1, 2)",
    "p = Element(s, 2)",
    "a = Area(p)",
], [mv("B", 2, 0), RELOAD])

# Polylines, circular arcs and sectors made by commands.
cases.case("polygonwalks", [
    "A = (0, 0)",
    "B = (4, 0)",
    "s = Sequence(PolyLine(A, B, (k, 3)), k, 1, 2)",
    "q = Element(s, 1)",
    "a = Sequence(CircularArc(A, B, (0, k)), k, 1, 2)",
    "b = Zip(CircularSector(A, P, B), P, {(0, 4), (-4, 0)})",
    "e = Element(a, 2)",
    "zz = Element(b, 1)",
    "w = Area(zz)",
], [mv("B", 2, 0), RELOAD])

# The number of polygons follows a slider.
cases.case("polygonwalks", [
    "A = (0, 0)",
    "n = 2",
    "s = Sequence(Polygon(A, (k, 0), (0, k)), k, 1, n)",
    "c = Length(s)",
    "a = Area(Element(s, n))",
], [setn("n", 3), mv("A", 1, 1), RELOAD])

# == list calls of three levels

cases.case("deeplists", [
    "d = {{{1, 2}, {3}}}",
    "a = d(1, 1)",
    "b = d(1, 1, 2)",
    "c = Length(d(1, 2))",
    "e = d(1, 2, 1)",
], [])

cases.case("deeplists", [
    "n = 1",
    "d = {{{1, 2}, {3}}, {{4}}}",
    "a = d(1, n)",
    "b = d(1, n + 1, 1)",
    "c = d(2, 1, n)",
], [setn("n", 2), RELOAD])

# == elements of lists of geometric objects

cases.case("objectelements", [
    "A = (1, 2)",
    "c = Circle(A, 1)",
    "d = Circle(A, 2)",
    "s = Segment(A, (4, 0))",
    "l = {c, d}",
    "e = Element(l, 2)",
    "r = l(1)",
    "m = {s, Line(A, (0, 0))}",
    "f = Element(m, 1)",
    "g = m(2)",
], [mv("A", 2, 1), RELOAD])

cases.case("objectelements", [
    "A = (1, 2)",
    "n = 3",
    "l = Sequence(Circle(A, k), k, 1, n)",
    "e = Element(l, 2)",
    "r = l(3)",
    "m = Sequence(Segment(A, (k, 0)), k, 1, 2)",
    "f = Element(m, 2)",
], [mv("A", 0, 0), setn("n", 4), RELOAD])

# == IndexOf of every kind of object

cases.case("indexofkinds", [
    "A = (0, 0)",
    "B = (3, 0)",
    "C = (0, 2)",
    "an = Angle(A, B, C)",
    "bn = Angle(C, B, A)",
    "jn = IndexOf(bn, {an, bn})",
    "ka = Curve(t, t^2, t, 0, 1)",
    "kb = Curve(t, t^2, t, 0, 2)",
    "mi = IndexOf(kb, {ka, kb})",
    "gl = Line(A, B)",
    "hl = Line(B, A)",
    "oi = IndexOf(hl, {gl, hl})",
    "ra = Ray(A, B)",
    "rb = Ray(A, C)",
    "ui = IndexOf(rb, {ra, rb})",
    "ea = Ellipse(A, B, 4)",
    "eb = Ellipse(A, B, 5)",
    "vi = IndexOf(eb, {ea, eb})",
    "ca = CircularArc(A, B, C)",
    "cb = CircularArc(A, C, B)",
    "wi = IndexOf(cb, {ca, cb})",
    "pa = Polygon(A, B, C)",
    "pb = Polygon(B, A, C)",
    "pi1 = IndexOf(pb, {pa, pb})",
], [mv("B", 4, 0)])

cases.case("indexofkinds", [
    "T = \"ab\"",
    "zt = IndexOf(true, {false, true})",
    "y1 = IndexOf({1, 2}, {{3}, {1, 2}})",
    "x1 = IndexOf(\"b\", {\"a\", \"b\"})",
    "v1 = Vector((1, 1), (2, 3))",
    "v2 = Vector((2, 3))",
    "u1 = IndexOf(v2, {v1, v2})",
], [])

# == Min and Max of a named interval

# A dependent interval: `SetValue(interval, ?)` undefines it.
cases.case("intervalbounds", [
    "b = 2",
    "interval = b < x < 3",
    "M = Max(interval)",
    "m = Min(interval)",
    "l = Max(interval) - Min(interval)",
], [run("SetValue(interval, ?)"), add("interval2 = 1 < x < 5")])

cases.case("intervalbounds", [
    "a = 1",
    "interval = a < x < 4",
    "M = Max(interval)",
    "m = Min(interval)",
    "w = 2Max(interval) + Min(interval)",
], [setn("a", 3), setn("a", 5), setn("a", 2), RELOAD])

# == ParseToNumber and ParseToFunction of one argument

# The parsed function and number follow a text set by a script.
cases.case("parsetext", [
    "t1 = \"x^2\"",
    "f = ParseToFunction(t1)",
    "a = f(3)",
    "t2 = \"7 + 1\"",
    "n = ParseToNumber(t2)",
], [run("SetValue(t1, \"x^3\")"), run("SetValue(t2, \"7 + 2\")"), RELOAD])

# The number follows the object its text names (`updateReferences`).
cases.case("parsetext", [
    "a = 2",
    "t2 = UnicodeToLetter(97) + \" + 1\"",
    "n = ParseToNumber(t2)",
    "t3 = \"sin(x) + 1\"",
    "f = ParseToFunction(t3)",
    "b = f(0)",
], [setn("a", 5), run("SetValue(t3, \"cos(x) + 1\")"), RELOAD, setn("a", 1)])

# Texts that give no function or no number.
cases.case("parsetext", [
    "f = ParseToFunction(\"x^2\")",
    "g = ParseToFunction(\"x+\")",
    "h = ParseToFunction(\"y\")",
    "m = ParseToNumber(\"7\")",
    "u = ParseToNumber(\"/\")",
], [RELOAD])

cases.write()
