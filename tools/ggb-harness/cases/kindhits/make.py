"""Writes inputs.json: the cases of KindHits.

Each case builds a construction and names one object. KindHits records
whether the reference shows the object in the graphics view, which pixels
of a 400 x 400 view (origin at 200, 200, 50 pixels a unit) hit it, and its
value and algebra texts. The options of a case are described in
KindHits.java. Run `harness.sh kind-hits` (in the pinned
container) afterwards.
"""

import json
import pathlib

CASES = []
LABELS = []


def case(topic, script, target, note, **options):
    n = sum(1 for c in CASES if c["topic"] == topic) + 1
    CASES.append({
        "id": f"kindhits-{topic}-{n:03d}",
        "topic": topic,
        "script": script,
        "target": target,
        "note": note,
        **options,
    })


def near(x, y, scale=(50, 50), half=15):
    """The window of 2 half x 2 half pixels around a point of the plane."""
    return [round(200 + x * scale[0]) - half, round(200 - y * scale[1]) - half, 2 * half, 2 * half]


def label(script, target, note, width=400, offset=None):
    """The place and the text of the label of `target`, switched on, in a view
    of `width` x 400 pixels; `offset` is where the user dragged it."""
    LABELS.append({
        "id": f"kindhits-label-{len(LABELS) + 1:03d}",
        "script": script,
        "target": target,
        "note": note,
        "width": width,
        **({"offset": offset} if offset else {}),
    })


# Cartesian curves (`DrawParametricCurve.hit`).
case("curve", ["c = Curve(cos(t), sin(t), t, 0, 2pi)"], "c", "closed curve")
case("curve", ["c = Curve(t, t^2, t, -2, 2)"], "c", "open curve")
case("curve", ["c = Curve(3cos(t), 2sin(t), t, 0, pi)"], "c", "half ellipse")
case("curve", ["r = 2", "O = (1, -1)", "c = Curve(t^2, sin(t), t, 0, 3)", "a = Dilate(c, r, O)"],
     "a", "image of a curve")
case("curve", ["c = Curve(t, sin(3t), t, -5, 5)"], "c", "curve leaving the view")

# Functions of two variables (`DrawInequality.hit`).
case("region", ["q(x,y) = x > 0 && y > 0 && x + y < 2"], "q", "bounded conjunction")
case("region", ["q(x,y) = y > x^2"], "q", "unbounded region")
case("region", ["h = 3", "q(x,y) = x > 0 && y > 0 && x + y < h"], "q", "region reading a number")
case("region", ["q(x,y) = x > 0 && y > 0 && x + y < 2 && x y + sin(x) > 5"], "q", "empty region")
case("region", ["f(x, y) = x^2 - y^2"], "f", "numeric function")
case("region", ["f(x, y) = x + y"], "f", "numeric linear function")
case("region", ["q(x,y) = x^2 + y^2 < 4 || x > 3"], "q", "disjunction")

# Numbers: typed, dependent and sliders (`GeoNumeric.showInEuclidianView`).
case("number", ["a = 3"], "a", "typed free number")
case("number", ["n = GCD(4, 6)"], "n", "dependent number")
case("number", ["a = Slider(0, 10, 1)"], "a", "slider")

# Booleans: typed, dependent and checkboxes.
case("boolean", ["b = true"], "b", "typed free boolean")
case("boolean", ["b = IsInteger(42)"], "b", "dependent boolean")
case("boolean", ["b = Checkbox()"], "b", "checkbox")
case("boolean", ["b = false"], "b", "typed false")

# A conic without real points (`DrawConic`, CONIC_EMPTY).
case("conic", ["k: x^2 + 1 = 0"], "k", "empty conic")
case("conic", ["k: x^2 + 4y^2 = 4"], "k", "ellipse")

# A circumcircular arc of three equal points.
case("arc", ["A = (1, 1)", "B = (1, 1)", "C = (1, 1)", "a = CircumcircularArc(A, B, C)"], "a",
     "degenerate arc")
case("arc", ["A = (1, 0)", "B = (0, 1)", "C = (-1, 0)", "a = CircumcircularArc(A, B, C)"], "a",
     "half circle")

# Implicit curves without a drawable piece.
case("implicit", ["A = (-3, 0)", "B = (3, 0)", "g = Line(A, B)", "P = Point(g)", "r = 2",
                  "k = Circle(P, r)", "c = Envelope(k, P)"], "c", "envelope 0 = 0")
case("implicit", ["c: x^4 - 4x^3 + 2x^2 y^2 + 14x^2 - 4x y^2 - 20x + y^4 - 6y^2 = -25"], "c",
     "two isolated points")
case("implicit", ["c: x^3 + y^3 = 1"], "c", "cubic")

# Pie charts (`DrawPieChart.hit` compares squared distances).
case("pie", ["chart = PieChart({2, 3}, (1, 1), -1)"], "chart", "negative radius")
case("pie", ["chart = PieChart({2, 3}, (1, 1), 1)"], "chart", "positive radius")

# A one-variable inequality (`DrawInequality` for a Boolean function).
case("function", ["a = 1", "f(x) = x < a"], "f", "inequality in x")
case("function", ["f(x) = x^2 - 2"], "f", "graph")

# One-variable inequalities (`DrawInequality1Var`, `GeoFunction.isInRegion`).
case("function", ["f(x) = x^2 < 1"], "f", "bounded strip")
case("function", ["f(x) = x < -1 || x > 1"], "f", "two half planes")
case("function", ["f(x) = x > -1 && x <= 2"], "f", "conjunction with a non-strict border")
case("function", ["f(x) = sin(2x) > 0"], "f", "periodic strips")
case("function", ["f(y) = y > 1"], "f", "inequality in y")
case("function", ["f(x) = x^2 < -1"], "f", "empty inequality")

# Images of curves (`GeoCurveCartesian.translate`, `dilate`, `matrixTransform`).
case("curve", ["c = Curve(cos(t), sin(t) + 1, t, 0, 3)", "u = Vector((1, 2))",
               "a = Translate(c, u)"], "a", "translation folds into a sum")
case("curve", ["c = Curve(t, t^2 - 1, t, -1, 1)", "a = Translate(c, Vector((-1, 2)))"], "a",
     "translation of a difference")
case("curve", ["c = Curve(t, 2, t, -1, 1)", "a = Translate(c, Vector((1, 1)))"], "a",
     "translation of a constant")
case("curve", ["c = Curve(t^2, sin(t), t, 0, 3)", "a = Dilate(c, 0.5)"], "a",
     "dilation from the origin")
case("curve", ["c = Curve(t^2, sin(t), t, 0, 3)", "a = Dilate(c, -2, (1, 1))"], "a",
     "negative dilation")
case("curve", ["c = Curve(t, 3 - t, t, 0, 2)", "a = Reflect(c, (1, -1))"], "a",
     "reflection in a point")
case("curve", ["c = Curve(t^2, sin(t), t, 0, 3)", "a = Rotate(c, 90°)"], "a",
     "rotation about the origin")
case("curve", ["c = Curve(t, t^2, t, -1, 1)", "a = Reflect(c, xAxis)"], "a",
     "reflection in the x-axis")
case("curve", ["k = 3", "c = Curve(k t, -t, t, 0, 1)", "a = Dilate(c, 1.5, (2, 0))"], "a",
     "image of a curve reading a number")
case("curve", ["c = Curve(t, 1 / t, t, -2, 2)"], "c", "curve through a pole")

# Angles (`DrawAngle`, angle sliders).
case("angle", ["α = Slider(0°, 180°, 1°)"], "α", "angle slider")
case("angle", ["α = 30°"], "α", "typed free angle")
case("angle", ["A = (2, 0)", "B = (0, 0)", "C = (0, 2)", "α = Angle(A, B, C)"], "α",
     "right angle of three points")

# A non-polynomial implicit curve.
case("implicit", ["c: x^2 + sin(2y) = 1"], "c", "implicit curve with a sine")

# Images under a matrix and a spline (`GeoCurveCartesian.matrixTransform`,
# `GeoFunction.toGeoCurveCartesian`, `AlgoSpline`).
case("curve", ["f(x) = x^2", "M = {{1, 2}, {0, 1}}", "a = ApplyMatrix(M, f)"], "a",
     "function graph under a matrix")
case("curve", ["c = Curve(t, sin(t), t, 0, 3)", "M = {{0, -1}, {1, 0}}",
               "a = ApplyMatrix(M, c)"], "a", "curve under a matrix")
case("curve", ["s = Spline({(0, 0), (1, 1), (2, 0)})"], "s", "spline")

# A zero-radius factor alongside a traced component.
case("implicit", ["c: (x^2 + y^2 - 4)((x - 3)^2 + (y - 1)^2) = 0"], "c",
     "circle and isolated point")

case("list", ["f(x) = x^2", "w = Dilate({f}, 2, (1, 1))"], "w",
     "anonymous function in a transformed list")

# Two curves without a coefficient matrix.
case("tracebudget", ["c: sin(x^2 + y^2) = cos(x y)"], "c", "waves crossing a hyperbola pattern")
case("tracebudget", ["c: sin(x^2) + cos(y^2) = sin(x) cos(y)"], "c", "waves of squares")
# Every member of a list has its own drawable (`DrawList.update`), however
# many there are.
CONIC = "q: x^2 / 3 + y^2 / 4 = 1"
CURVE = "q = Curve(t^2 / 4, t, t, -2, 2)"
MOVED = "Vector((k / 2 - 3, 0))"
for lines, note in (
    (["L = Sequence(Circle((k / 2 - 3, 0), 1), k, 1, 10)"], "ten circles"),
    (["L = Sequence((k / 40 - 4, k / 40 - 4), k, 1, 300)"], "300 points"),
    (["L = Sequence(x / 4 + k / 2 - 3, k, 1, 10)"], "ten functions"),
    ([CONIC, f"L = Sequence(Translate(q, {MOVED}), k, 1, 10)"], "ten conics"),
    (["L = Sequence(Semicircle((k / 2 - 2, 0), (k / 2 - 4, 0)), k, 1, 10)"], "ten arcs"),
    ([CURVE, f"L = Sequence(Translate({{q}}, {MOVED}), k, 1, 10)"], "ten curves in ten lists"),
    (["L = Sequence(Circle((k / 50 - 3, k / 50 - 3), 0.5), k, 1, 300)"], "300 circles"),
):
    case("listall", lines, "L", note)

# The stroke belongs to the reach (`strokedShape`), except for functions,
# lines and segments. Every pixel near one point of the outline.
CIRCLES = "k = Sequence(Circle((0, 0), n), n, 1, 2)"
ARC = "k = CircularArc((0, 0), (2, 0), (0, 2))"
SECTOR = "k = CircularSector((0, 0), (2, 0), (0, 2))"
POLYLINE = "k = PolyLine((0, 0), (2, 1), (1, 3))"
LOCUS = ["c = Circle((0, 0), 2)", "P = Point(c)", "M = Midpoint(P, (0, 0))", "k = Locus(M, P)"]


def image(shape):
    """A list `k` with an unnamed copy of a shape."""
    return [f"k = Sequence({shape}, n, 1, 1)"]


for script, at, note, widths in (
    (["k: x^2 + y^2 = 4"], (1.2, 1.6), "circle of an equation", (0, 1, 5, 13)),
    (["k = Circle((0, 0), 2)"], (1.2, 1.6), "circle", (0, 1, 5, 13)),
    (["k: x^2 + 4y^2 = 4"], (1.2, 0.8), "ellipse", (0, 1, 5, 13)),
    (["k: y = x^2"], (1, 1), "parabola", (0, 1, 5, 13)),
    (["k: x y = 1"], (1, 1), "hyperbola", (0, 1, 5, 13)),
    ([ARC], (1.2, 1.6), "arc", (0, 1, 5, 13)),
    ([ARC], (2, 0), "end of an arc", (13,)),
    ([SECTOR], (1.2, 1.6), "sector", (0, 1, 5, 13)),
    ([SECTOR], (2, 0), "corner of a sector", (0, 13)),
    (["k: x y = 0"], (0, 0), "two lines", (1, 5, 13)),
    (["k = Curve(t, t^2, t, -2, 2)"], (1, 1), "curve", (1, 5, 13)),
    ([POLYLINE], (2, 1), "polyline", (1, 5, 13)),
    (LOCUS, (0.6, 0.8), "locus", (1, 5, 13)),
    (["k: x^3 + y^3 = 1"], (0.8, 0.8), "implicit curve", (1, 5, 13)),
    (["k(x) = x^2"], (1, 1), "function", (1, 5, 13)),
    ([CIRCLES], (1.2, 1.6), "list of circles", (1, 5, 13)),
    (["k = Sequence(n x^2, n, 1, 1)"], (1, 1), "list of a function", (13,)),
    (image("PolyLine((0, 0), (2, 1), (1, 3))"), (2, 1), "list of a polyline", (13,)),
    (image("Semicircle((-2, 0), (2, 0))"), (1.2, 1.6), "list of an arc", (13,)),
    (image("Segment((0, 0), (2, 1))"), (1, 0.5), "list of a segment", (13,)),
    (["c: x^2 + 4y^2 = 4", "k = {c}"], (1.2, 0.8), "list of a named ellipse", (13,)),
):
    for thickness in widths:
        # an unfilled sector: the outline alone
        case("thickness", script, "k", f"{note}, thickness {thickness}", thickness=thickness,
             window=near(*at), **({"opacity": 0} if script == [SECTOR] else {}))
# Dashed or not, a conic is hit along its whole outline (`decoStroke`).
case("thickness", ["k: x^2 + y^2 = 4"], "k", "dashed circle", line_type=15, window=near(1.2, 1.6))

# Another scale on each axis: the shape on the screen is hit.
for scale in ((50, 25), (25, 50)):
    for script, at, note in (
        (["k = Circle((0, 0), 0.3)"], (0, 0), "small circle"),
        (["k = Circle((0, 0), 2)"], (1.2, 1.6), "circle"),
        (["k: x^2 + y^2 = 4"], (1.2, 1.6), "circle of an equation"),
        (["k: x^2 + 4y^2 = 4"], (1.2, 0.8), "ellipse"),
        (["k: y = x^2"], (1, 1), "parabola"),
        (["k: x y = 1"], (1, 1), "hyperbola"),
        (["k: x^2 - 4y^2 = 0"], (1, 0.5), "two lines"),
        ([ARC], (1.2, 1.6), "arc"),
        (["k(x) = x^2"], (1.5, 2.25), "function"),
        ([CIRCLES], (1.2, 1.6), "list of circles"),
    ):
        case("scales", script, "k", f"{note} at {scale[0]} and {scale[1]} pixels a unit",
             scale=scale, window=near(*at, scale, 25 if note == "small circle" else 15))
case("scales", ["r = 2", "k = Circle((0, 0), r)"], "k", "circle that grows", scale=(50, 25),
     then=["r = 3", "r = 1"])

# The inside of filled shapes.
TRIANGLE = "k = Polygon((0, 0), (3, 0), (1, 2))"
for opacity in (0, 0.5):
    for script, note in (
        (["k = Circle((0, 0), 2)"], "circle"),
        ([ARC], "arc"),
        ([SECTOR], "sector"),
        (["k = Curve(2cos(t), sin(t), t, 0, 2pi)"], "closed curve"),
        ([TRIANGLE], "polygon"),
        (image("Polygon((0, 0), (3, 0), (1, 2))"), "list of a polygon"),
        (image("CircularArc((0, 0), (2, 0), (0, 2))"), "list of an arc"),
        (["k: x^2 + y^2 = 0"], "conic of one point"),
        (["k = Circle((1, 1), 0)"], "circle of radius 0"),
        (["k: (x - y)^2 = 0"], "double line"),
    ):
        case("filling", script, "k", f"{note}, opacity {opacity}", opacity=opacity)
for script, at, note, thickness in (
    (["k = Circle((0, 0), 2)"], (1.2, 1.6), "circle without an outline", 0),
    (["k: x^2 + 4y^2 = 4"], (1.2, 0.8), "ellipse without an outline", 0),
    ([ARC], (1.2, 1.6), "arc without an outline", 0),
    ([ARC], (1, 1), "chord of an arc", 0),
    ([SECTOR], (1.2, 1.6), "sector without an outline", 0),
    ([SECTOR], (2, 0), "corner of a sector without an outline", 0),
    ([TRIANGLE], (3, 0), "corner of a polygon", 5),
    (["k: x^2 + y^2 = 0"], (0, 0), "conic of one point", 5),
):
    case("filling", script, "k", note, opacity=0.5, thickness=thickness,
         window=near(*at, half=20))
case("filling", [TRIANGLE], "k", "corner of an unfilled polygon", opacity=0,
     window=near(3, 0, half=20))
case("filling", ["k = Polygon((0, 0), (0.3, 0), (0.1, 0.2))"], "k", "small polygon", opacity=0.5,
     window=near(0.1, 0.1, half=20))
for shape in ("Polygon((0, 0), (3, 0), (1, 2))", "CircularSector((0, 0), (2, 0), (0, 2))"):
    case("filling", image(shape), "k", "list with the default filling")

# Curves that turn often or run through poles: every branch of the drawn path
# is hit, and no piece across a pole.
WAVES = "Curve(t, sin(200t), t, -3, 3)"
POLES = "Curve(t, tan(t), t, -5, 5)"
HYPERBOLA = "Curve(1/t, t, t, -3, 3)"
for shape, note in ((WAVES, "waves"), (POLES, "poles"), (HYPERBOLA, "pole at infinity"),
                    ("Curve(t^2, t^3 - 3t, t, -4, 4)", "loop leaving the view")):
    case("wildcurve", [f"k = {shape}"], "k", note)
case("wildcurve", [f"k = {WAVES}"], "k", "top of the waves", window=near(1, 1))
case("wildcurve", [f"k = {POLES}"], "k", "beside a pole", window=near(1.5707963, 3))
case("wildcurve", ["k = Curve(t, t^2 / 2, t, -2, 2)"], "k", "chord of a filled curve",
     opacity=0.5, window=near(0, 2))
case("wildcurve", ["n = 1", "k = Curve(t, sin(n t), t, -3, 3)"], "k", "waves of a slider",
     then=["n = 150", "n = 2"])
for shape, note in (("Curve(t, t^2, t, -2, 2)", "parabola"), (WAVES, "waves"),
                    (HYPERBOLA, "pole at infinity")):
    case("wildcurve", [f"c = {shape}", "k = {c}"], "k", f"list of a curve, {note}")
for shape in ("Curve(t, t^2, t, -2, 2)", HYPERBOLA, "Curve(2cos(t), sin(t), t, 0, 2pi)"):
    case("wildcurve", [f"c = {shape}", "k = Translate({c}, Vector((1, -1)))"], "k",
         "list of an unnamed image")

# Regions that are never drawn: a comparison is neither polynomial nor linear
# in one variable, has a degree over 9 in one, or a part is no comparison.
for region, note in (
    ("sin(x y) > 0", "sine of both"),
    ("sin(x) > 0", "sine of x"),
    ("sin(x) + sin(y) > 0.5", "sum of sines"),
    ("sin(x) + y > 0.5", "linear in y"),
    ("x + e^y > 1", "linear in x"),
    ("x^10 + y^10 < 1", "degree 10"),
    ("x^11 + y^2 < 1", "degree 11 in x"),
    ("x^2 + y^10 < 1", "degree 10 in y"),
    ("x^9 + y^9 < 1", "degree 9"),
    ("x^6 y^6 < 1", "degree 12 of a product"),
    ("x^12 < 1", "degree 12 in x alone"),
    ("y > x^12", "degree 12, linear in y"),
    ("x > 0 && x^10 + y^10 < 1", "conjunction with degree 10"),
    ("x < 0 || sin(x y) > 0", "disjunction with a sine"),
    ("!(x^10 + y^10 < 1)", "negation of degree 10"),
    ("x == y", "equal numbers"),
    ("x != y", "different numbers"),
    ("x > 0 && x == y", "conjunction with equal numbers"),
    ("(x > 0) == (y > 0)", "equal truth values"),
    ("(x > 0) != (y > 0)", "different truth values"),
    ("(x > 0) == (sin(x y) > 0)", "equal truth values with a sine"),
    ("x > 0 && true", "conjunction with a constant"),
):
    case("undrawn", [f"q(x,y) = {region}"], "q", note)
case("undrawn", ["q(x,y) = y > sin(x) + random() / 10^9 * 5"], "q", "linear in y with a random number")
case("undrawn", ["b = true", "q(x,y) = x > 0 && b"], "q", "conjunction with a Boolean object",
     then=["b = false", "b = true"])
case("undrawn", ["n = 4", "q(x,y) = x^n + y^4 < 1"], "q", "degree of a slider",
     then=["n = 12", "n = 4"])

# Labels of areas, charts, polygons and regions.
F = "f(x) = x^2 / 4 + 1"
G = "g(x) = x"
for lines, note in (
    ([F, "a = Integral(f, -1, 2)"], "integral of a function"),
    ([F, "a = Integral(f, 2, -1)"], "integral from right to left"),
    ([F, "a = Integral(f, -20, 1)"], "integral that begins far outside the view"),
    ([F, G, "a = Integral(f, g, -1, 2)"], "integral between two functions"),
    ([F, "a = UpperSum(f, -1, 2, 4)"], "sum"),
    ([F, "A = (1, f(1))", "t = Tangent(A, f)", "a = Slope(t)"], "slope"),
    (["a = BarChart({1, 2, 3}, {2, 1, 3})"], "bars"),
    (["a = BarChart({1, 2, 3}, {2, 1, 0}, 0.5)"], "bars, the last without a height"),
    (["a = BarChart({1, 2, 3}, {2, 1, 3}, 0)"], "bars without a width"),
    (["a = BarChart(-2, 1, {1, 2, 3})"], "bars of an interval"),
    (["a = BoxPlot(1, 0.5, {-2, 0, 1, 2, 3})"], "box plot"),
    (["a = BoxPlot(1, 0.5, {-3, 0, 0.2, 0.3, 0.5, 3}, true)"], "box plot with outliers"),
    (["a = Histogram({-2, 0, 1, 2}, {1, 2, 3})"], "histogram"),
    (["a = StickGraph({1, 2, 3}, {2, 1, 3})"], "sticks"),
    (["a = StickGraph({1, 2, 3}, {2, 1, 3}, true)"], "horizontal sticks"),
    (["a = StepGraph({1, 2, 3}, {2, 1, 3})"], "steps"),
    (["a = StepGraph({1, 2, 3}, {2, 1, 3}, true)"], "joined steps"),
    (["a = StepGraph({1, 2, 3}, {2, 1, 3}, true, -2)"], "joined steps with points"),
):
    label(lines, "a", note)
label(["a = BarChart({1, 2, 3}, {2, 1, 3})"], "a", "dragged label of bars", offset=[-30, 20])
label(["p = Polygon({(0, 0), (3, 0), (1, 2)})"], "p", "polygon")
label(["p = Polygon({(0, 0), (9, 0.2), (1, 2), (-1, 1.3)})"], "p", "polygon leaving the view")
label(["p = Polyline({(0, 0), (3, 0), (1, 2)})"], "p", "polyline")
label(["p = Polyline({(1, 1), (?, ?), (3, 0), (1, 2)})"], "p", "polyline with a gap")
label(["p = Polygon({(0, 0), (3, 0), (1, 2)})"], "p", "dragged label", offset=[20, -10])
for line, note in (
    ("r(x) = x > 1", "in x"),
    ("r(x) = -1 < x < 2", "interval in x"),
    ("r(x) = x < -1 || x > 2", "two rays in x"),
    ("r(x) = x > 9", "border outside the view"),
    ("r(x) = x > -9", "border left of the view"),
    ("r(y) = y > 1", "in y"),
    ("r(x, y) = x > 1", "half plane in x"),
    ("r(x, y) = y > 1", "half plane in y"),
    ("r(x, y) = y > 9", "half plane above the view"),
    ("r(x, y) = y > x", "half plane"),
    ("r(x, y) = y < x / 3 + 1", "flat half plane"),
    ("r(x, y) = y > -3x + 2", "steep half plane"),
    ("r(x, y) = x^2 + y^2 < 4", "disc"),
    ("r(x, y) = x^2 / 4 + y^2 > 1", "outside of an ellipse"),
    ("r(x, y) = y > x^2 - 1", "above a parabola"),
    ("r(x, y) = y > sin(x)", "above a function of x"),
    ("r(x, y) = x > sin(y)", "beside a function of y"),
    ("r(x, y) = y^4 + x^4 < 3", "implicit border"),
    ("r(x, y) = y > x && y < 2", "conjunction"),
    ("r(x, y) = y < 2 && y > x", "conjunction in the other order"),
    ("r(x, y) = y < 2 || x^2 + y^2 < 4", "disjunction"),
    ("r(x, y) = (y > 1 && x > 2) || y < x", "nested"),
    ("r(x, y) = !(y > x)", "negation"),
):
    label([line], "r", note)
label(["r(x) = x > 9"], "r", "border right of the height of a wide view", width=800)
label(["r(x) = x > 9 || x < 1"], "r", "last border right of the height", width=800)
label(["r(x) = x > 1"], "r", "dragged label in x", offset=[30, 20])
label(["r(x, y) = y > 1"], "r", "dragged label in y", offset=[30, 20])
label(["r(x, y) = y > sin(x)"], "r", "dragged label at a function", offset=[-30, 40])
label(["r(x, y) = y > x"], "r", "dragged label at a line", offset=[30, 40])
label(["r(x, y) = x^2 + y^2 < 4"], "r", "dragged label at a conic", offset=[30, 40])

out = pathlib.Path(__file__).with_name("inputs.json")
out.write_text(json.dumps({"cases": CASES, "labels": LABELS}, indent=1, ensure_ascii=False) + "\n")
print(f"{out}: {len(CASES)} cases, {len(LABELS)} labels")
