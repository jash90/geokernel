"""Writes inputs.json: the cases of KindHits.

Each case builds a construction and names one object. KindHits records
whether the reference shows the object in the graphics view, which pixels
of a 400 x 400 view (origin at 200, 200, 50 pixels a unit) hit it, and its
value and algebra texts. Run `harness.sh kind-hits` (in the pinned
container) afterwards.
"""

import json
import pathlib

CASES = []


def case(topic, script, target, note):
    n = sum(1 for c in CASES if c["topic"] == topic) + 1
    CASES.append({
        "id": f"kindhits-{topic}-{n:03d}",
        "topic": topic,
        "script": script,
        "target": target,
        "note": note,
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

out = pathlib.Path(__file__).with_name("inputs.json")
out.write_text(json.dumps({"cases": CASES}, indent=1, ensure_ascii=False) + "\n")
print(f"{out}: {len(CASES)} cases")
