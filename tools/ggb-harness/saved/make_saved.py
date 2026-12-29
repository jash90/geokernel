#!/usr/bin/env python3
"""Writes saved/saved.json: constructions saved after edits.

Each case gives raw GeoGebra input lines and optional steps to move points,
change a number, enable animation, set an angle style, rename an object, or
set presentation properties (`style`).
It can also set the angle unit or hide specific objects. The harness
(`harness.sh saved`) writes the construction file and GeoGebra's own values
at that moment. The importer checks intersection and tangent output order
after edits, angles under both units, and values of saved expressions.
Fixed seeds keep the input deterministic. New cases are appended to their topic.
"""

import json
import random
from pathlib import Path


def fmt(v):
    v = round(float(v), 6)
    return str(int(v)) if v == int(v) else ("%.6f" % v).rstrip("0")


def pt(label, x, y):
    return f"{label} = ({fmt(x)}, {fmt(y)})"


def mv(label, x, y):
    return {"action": "move", "label": label, "x": round(float(x), 6), "y": round(float(y), 6)}


cases = []
counters = {}
rng = random.Random()


def topic(name):
    rng.seed(f"saved-{name}", version=2)


def case(name, script, steps, unit=None, hidden=None, archive=False,
         images=None, after_images=None, typed_snapshot=False, infinite_values=False, rounding=None):
    counters[name] = counters.get(name, 0) + 1
    entry = {"id": f"saved-{name}-{counters[name]:03d}"}
    if unit:
        entry["angle_unit"] = unit
    if rounding:
        entry.update(rounding)
    if hidden:
        entry["hidden"] = hidden
    if archive:
        entry["archive"] = True
    entry["script"] = script
    if images:
        entry["images"] = images
    if after_images:
        entry["after_images"] = after_images
    if typed_snapshot:
        entry["typed_snapshot"] = True
    if infinite_values:
        entry["infinite_values"] = True
    entry["steps"] = steps
    cases.append(entry)


def r2(lo=-6.0, hi=6.0):
    return round(rng.uniform(lo, hi), 2)


case("curve-branch",
     ["a = 0", "c = Curve(t^2, t * (t^2 - 1) + a * t, t, -2, 2)",
      "P = Point(c)", "Q = Point(c)", "p = PathParameter(P)", "q = PathParameter(Q)"],
     [{"action": "curve_parameter", "label": "P", "value": 1},
      {"action": "curve_parameter", "label": "Q", "value": -1}])

# A line and a circle: the line is dragged (both points, or one) before saving,
# including through the direction that swaps the order of the two points.
topic("lc")
for n in range(24):
    ax, ay, r = r2(-3, 3), r2(-3, 3), round(rng.uniform(1.5, 4), 2)
    cx, cy = ax - 5, round(ay + rng.uniform(-0.5, 0.5), 2)
    dx, dy = ax + 5, round(ay + rng.uniform(-0.5, 0.5), 2)
    steps = []
    for _ in range(rng.randint(1, 4)):
        which = rng.choice(["C", "D", "A"])
        if which == "A":
            steps.append(mv("A", ax + r2(-1, 1), ay + r2(-1, 1)))
        elif which == "C":
            steps.append(mv("C", cx + r2(-3, 8), ay + r2(-2, 2)))
        else:
            steps.append(mv("D", dx + r2(-8, 3), ay + r2(-2, 2)))
    if n % 4 == 3:  # reverse the direction of the line
        steps += [mv("C", dx, dy), mv("D", cx, cy)]
    case("lc", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                pt("C", cx, cy), pt("D", dx, dy), "f = Line(C, D)", "P = Intersect(f, k)"],
         steps)

# Two circles: centres and radii change before saving.
topic("cc")
for n in range(24):
    ax, ay = r2(-3, 3), r2(-3, 3)
    bx, by = round(ax + rng.uniform(2, 4), 2), round(ay + rng.uniform(-2, 2), 2)
    r, s = round(rng.uniform(1.5, 3), 2), round(rng.uniform(1.5, 3), 2)
    steps = []
    for _ in range(rng.randint(1, 4)):
        if rng.random() < 0.5:
            steps.append(mv("A", ax + r2(-2, 2), ay + r2(-2, 2)))
        else:
            steps.append(mv("B", bx + r2(-2, 2), by + r2(-2, 2)))
    if n % 4 == 3:  # swap the centres
        steps += [mv("A", bx, by), mv("B", ax, ay)]
    case("cc", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                pt("B", bx, by), f"s = {fmt(s)}", "c = Circle(B, s)", "P = Intersect(k, c)"],
         steps)

# Tangents from a point to a circle: the point goes round the circle.
topic("tangent")
for n in range(16):
    ax, ay, r = r2(-2, 2), r2(-2, 2), round(rng.uniform(1, 3), 2)
    px, py = round(ax + r + rng.uniform(1, 3), 2), r2(-2, 2)
    steps = []
    for _ in range(rng.randint(1, 3)):
        steps.append(mv("P", ax + rng.choice([-1, 1]) * (r + rng.uniform(0.5, 4)),
                        ay + rng.choice([-1, 1]) * (r + rng.uniform(0.5, 4))))
    if n % 4 == 3:
        steps.append(mv("A", ax + r2(-2, 2), ay + r2(-2, 2)))
    case("tangent", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                     pt("P", px, py), "t = Tangent(P, k)"], steps)

# The very first update after creation: GeoGebra fixes its permutation of the
# two points then (AlgoIntersectLineConic / AlgoIntersectConics:
# `isPermutationNeeded`), so the first move reverses the line's direction (C
# past D), or swaps the two centres, and nothing else happens before saving.
topic("firstmove")
for n in range(12):
    ax, ay, r = r2(-3, 3), r2(-3, 3), round(rng.uniform(1.5, 4), 2)
    cx, cy = ax - 5, round(ay + rng.uniform(-0.5, 0.5), 2)
    dx, dy = ax + 5, round(ay + rng.uniform(-0.5, 0.5), 2)
    case("firstmove", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                       pt("C", cx, cy), pt("D", dx, dy), "f = Line(C, D)",
                       "P = Intersect(f, k)"],
         [mv("C", dx + 1, dy), mv("D", cx - 1, cy)] if n % 2 else [mv("C", dx + 1, dy)])
for n in range(12):
    ax, ay = r2(-3, 3), r2(-3, 3)
    bx, by = round(ax + rng.uniform(2, 4), 2), round(ay + rng.uniform(-2, 2), 2)
    r, s = round(rng.uniform(1.5, 3), 2), round(rng.uniform(1.5, 3), 2)
    case("firstmove", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                       pt("B", bx, by), f"s = {fmt(s)}", "c = Circle(B, s)",
                       "P = Intersect(k, c)"],
         [mv("A", bx + 0.5, by)] if n % 2 else [mv("A", bx + 0.5, by), mv("B", ax - 0.5, ay)])

# A labelled second output on a tangent point. `avoidDoubleTangentPoint` drops
# the doubled point only when it is not labelled; `Intersect(f, k)` labels both
# outputs, so GeoGebra keeps the second point (equal to the first) defined.
# The line, or the second circle, is moved onto tangency, keeping the order.
topic("doubletangent")
# Whole numbers, so that the discriminant is exactly zero at tangency.
for n in range(6):
    ax, ay, r = rng.randint(-3, 3), rng.randint(-3, 3), rng.randint(2, 4)
    cx, dx = ax - 5, ax + 5
    y0 = ay + rng.randint(-1, 1)
    top = ay + r if n % 2 == 0 else ay - r
    case("doubletangent", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                           pt("C", cx, y0), pt("D", dx, y0), "f = Line(C, D)",
                           "P = Intersect(f, k)"],
         [mv("C", cx, top), mv("D", dx, top)])
for n in range(6):
    ax, ay = rng.randint(-3, 3), rng.randint(-3, 3)
    r, s = rng.randint(2, 3), rng.randint(2, 3)
    sign = 1 if n % 2 == 0 else -1
    # externally tangent: centres r + s apart on the x axis through A
    case("doubletangent", [pt("A", ax, ay), f"r = {fmt(r)}", "k = Circle(A, r)",
                           pt("B", ax + sign * (r + s - 1), ay), f"s = {fmt(s)}",
                           "c = Circle(B, s)", "P = Intersect(k, c)"],
         [mv("B", ax + sign * (r + s), ay)])

# Angles saved under each angle unit, after moving the points.
topic("angle")
for unit in ("degree", "radiant"):
    for n in range(8):
        a = (r2(-3, 3), r2(-3, 3))
        b = (round(a[0] + rng.uniform(1, 4), 2), r2(-3, 3))
        c = (r2(-3, 3), round(a[1] + rng.uniform(1, 4), 2))
        steps = [mv("B", b[0] + r2(-1, 1), b[1] + r2(-1, 1)),
                 mv("C", c[0] + r2(-1, 1), c[1] + r2(-1, 1))]
        case("angle", [pt("A", *a), pt("B", *b), pt("C", *c),
                       "a = Angle(B, A, C)", "b = Angle(C, A, B)"], steps, unit)

expressions = [
    "A = (1, 2)", "B = (4, -1)", "v_{0x} = 2",
    "C = (x(A), y(B) + 2)", "s = Segment(A, C)",
    "φ = x(C) + π", "a = sin(30° + v_{0x}°)",
    "f(x) = If[-4 < x, v_{0x} ⋅ x² + y(C), x - 1]",
    "t(x) = If[f(x) > 0 ∧ x > 0, f(x)]",
    "g(x) = If[x ≤ -2 ∨ x ≥ 2, t(x) + 1, If[x ≠ 0, f(x), a]]",
    "n = If[x(A) ≥ 0, g(x(A)), φ]",
    "Q = (n, f(y(A)))", "valid = x(A) ≥ 0",
    "j_{xy}(x) = f(x) + 1", "d = j_{xy}(y(A))",
    "ang = (v_{0x} + 30)°",
    "bad = x(A) + Limit(x^2, v_{0x})", "lost = bad + 1",
    "multi(x, y) = x + y", "control = Checkbox()",
    "button = Button()", "field = InputBox(v_{0x})",
]
hidden = ["C", "s"]
case("expressions", expressions, [], hidden=hidden)
move = mv("A", 2, 1)
case("expressions", expressions, [move], hidden=hidden)
case("expressions", expressions,
     [move, {"action": "set_number", "label": "v_{0x}", "value": 5}], hidden=hidden)

paths = [
    "A = (1, 2)", "B = (9, 6)", "s = Segment(A, B)", "l = Line(A, B)",
    "f(x) = x² + y(A) - 3", "c = Circle(A, 3)", "S = Point(s)", "L = Point(l)",
    "F = Point(f)", "C = Point(c)", "D = Point(s, 0.25)", "u = Vector(S, L)",
    "d = Segment(F, C)", "p = PerpendicularLine(S, l)", "q = PerpendicularLine(L, l)",
    "ts = PathParameter(S)", "tl = PathParameter(L)", "tf = PathParameter(F)",
    "tc = PathParameter(C)",
]
dragged = [mv("S", 5, 5), mv("L", -3, 1), mv("F", 2.25, 3), mv("C", 2, -4),
           {"action": "animate", "label": "S"}]
case("paths", paths, dragged)
case("paths", paths, dragged + [mv("B", 7, 3), mv("A", -1, 1), mv("F", -2.5, 2)])

case("review", ["n = 400", "ang = (n + 30)°", "acute = (n - 10)°",
                "reflex = (n + 30)°", "raw = (n + 30)°", "turn = ang / 1°",
                "A = (sqrt(2), 1)", "B = (3, 4)", "C = (2, 5)",
                "a = 2π", "d = 1/3", "P = If(n > 0, A, B)",
                "q = {A, d, 5, a}", "flat(x) = 4", "tri = Polygon(A, B, C)",
                "len = 5", "el = Ellipse(A, B, len)",
                "e = x(A) + Limit(x^2, n)", "lost = e + 1", "Euler = ℯ + 1"],
     [{"action": "angle_style", "label": "ang", "value": 0},
      {"action": "angle_style", "label": "acute", "value": 1},
      {"action": "angle_style", "label": "reflex", "value": 2},
      {"action": "rename", "label": "P", "name": "chosen"}])

case("coordinates", ["a = 2", "b = 3", "P = $point(a, b)",
                     "Q = $point(1/2, 3)", "v = $vector(a, b)",
                     "w = $vector(1/2, 3)"], [])

inline = ["A = (1, 2)", "u = (2, -1)", "a = 3", "v = Vector(A, (4, 1))",
          "s = Segment(A, A + (2, 0))", "w = Vector(2u)",
          "d = UnitVector(2u)", "c = Circle(A, 2a)", "t = Tangent(a, x^2 + a)",
          "e1 = Segment(A, (x(u), y(u)))", "e2 = Segment(A, A + u)",
          # CommandsTest.cmdCircle
          "k = Circle((1, 1), 42)", "j = Circle((1, 1), (2, 1/2))"]
case("inline", inline, [])
case("inline", inline, [mv("A", 4, 1), {"action": "set_number", "label": "a", "value": 2}])

controls = ["A = (2, 1)", "B = (4, 3)", "a = Slider(0, 8, 0.5)",
            "s = Segment(A, B)", "check = Checkbox(\"Show\", {A, s})",
            "run = Button(\"Apply\")", "field = InputBox(a)", "empty = InputBox()",
            "pos = a > 2"]
edits = [{"action": "set_number", "label": "a", "value": 3},
         {"action": "condition", "label": "B", "expression": "a > 2"},
         {"action": "click_script", "label": "run", "text": "SetValue(a, 7)\nSetValue(a, 6)"}]
case("controls", controls, edits)
case("controls", controls, edits + [{"action": "set_boolean", "label": "check", "value": False}])

case("elements", ["A = (0, 0)", "B = (3, 0)", "C = (4, 2)",
                  "p = PolyLine({A, B, C})", "P = Point(p)", "Q = (x(P), y(P)^2)",
                  "trace = Locus(Q, P)", "f = Curve(cos(t), sin(t), t, 0, 2)",
                  "n = Length(f, 0, 1)"], [])

texts = [
    'marker = "Anchor label"',
    "P = (1.235, -2.246)", "a = 4.1256", "theta = 30.1256°",
    'caption = "Fixed panel #1 & notes"',
    'note = "Survey note\nsecond line"',
    'readout = "a = " + a + "; P = " + P + "; θ = " + theta',
    r'formula = "\frac{1}{2}\\\frac{3}{4}"',
    "turned = VerticalText(formula)",
    'hiddenText = "Hidden label"',
    'atPoint = Text("Placed by command", P, true, false, 0, 1)',
]
text_placement = [
    {"action": "text_screen", "label": "caption", "x": 51, "y": 73},
    {"action": "text_world", "label": "note", "x": -3, "y": 2},
    {"action": "text_anchor", "label": "marker", "point": "P"},
    {"action": "text_world", "label": "readout", "x": -1, "y": 3},
    {"action": "text_font", "label": "formula", "latex": True, "serif": True,
     "size": 1.4, "style": 3},
]
case("texts", texts, text_placement, hidden=["hiddenText"], archive=True)
case("texts", texts, text_placement + [mv("P", 3.456, 2.468),
     {"action": "set_number", "label": "a", "value": 8.5678}],
     hidden=["hiddenText"], archive=True)

text_equations = [
    "a = 2", "l: y = a x + 1", "p: y = a x^2 - x + 1",
    "A = (0, 1)", "B = (1, 3)", "e = Line(A, B)", "g = Line(A, B)", "r = Line(A, B)",
    "lText = Text(l)", "pTex = FormulaText(p)", "eText = Text(e)",
    "gText = Text(g)", "rText = Text(r)",
]
equation_styles = [
    {"action": "line_style", "label": "e", "form": "EXPLICIT"},
    {"action": "line_style", "label": "g", "form": "GENERAL"},
    {"action": "line_style", "label": "r", "form": "PARAMETRIC", "parameter": "u"},
]
case("text-equations", text_equations, equation_styles)
case("text-equations", text_equations, equation_styles + [
    {"action": "set_number", "label": "a", "value": -3},
])

conic_styles = [
    ("pe", "pe: y = x^2 - 4x + 7", "EXPLICIT"),
    ("pv", "pv: y = x^2 - 4x + 7", "VERTEX"),
    ("pc", "pc: x = 2y^2 + 8y + 11", "CONICFORM"),
    ("ps", "ps: y^2 = 4x", "SPECIFIC"),
    ("s", "s = Circle(C, 3)", "SPECIFIC"),
    ("cp", "cp = Circle(O, 3)", "PARAMETRIC"),
    ("ee", "ee: 4x^2 + 9y^2 = 36", "SPECIFIC"),
    ("h", "h: 4x^2 - 9y^2 = 36", "SPECIFIC"),
    ("di", "di: x^2 - y^2 = 0", "SPECIFIC"),
    ("dp", "dp: x^2 - y^2 = 0", "PARAMETRIC"),
    ("pp", "pp: (x - 1)^2 = 4", "PARAMETRIC"),
    ("pl", "pl: (x - 1)^2 = 0", "PARAMETRIC"),
    ("sp", "sp: x^2 + y^2 = 0", "PARAMETRIC"),
]
case("text-conic-styles",
     ["C = (1, -2)", "O = (0, 0)"] + [source for _, source, _ in conic_styles]
     + [f"{label}Text = Text({label})" for label, _, _ in conic_styles]
     + [f"{label}TeX = FormulaText({label})" for label, _, _ in conic_styles],
     [{"action": "conic_style", "label": label, "form": form}
      for label, _, form in conic_styles])

text_template = ["a = 3", 't = "value: " + a']
latex = {"action": "text_font", "label": "t", "latex": True, "size": 1, "style": 0}
case("text-template", text_template, [latex])
case("text-template", text_template,
     [latex, {"action": "set_number", "label": "a", "value": 3.141592653589793}])

case("slider-bounds", ["n = Slider(0, 10)", "m = Slider(0, 10)", "k = Slider(0, 10)", "a = 2", "q = 2n"],
     [{"action": "set_number", "label": "n", "value": 9},
      {"action": "slider_bounds", "label": "n", "max": "a + 3"},
      {"action": "slider_bounds", "label": "m", "min": "a - 1"},
      {"action": "slider_bounds", "label": "k", "min": "-3", "max": "Limit(x^2, a)"}])

image_points = ["A = (-2, -1)", "B = (1, 0)", "D = (-1, 2)"]
anchor_image = {"label": "anchoredImage", "file": "generated/tile.png",
                "corners": ["A", "B", "D"], "alpha": 0.5, "crop": [2, 1, 8, 6]}
image_edits = [
    {"action": "move", "label": "A", "x": -3, "y": 0},
    {"action": "move", "label": "D", "x": -2, "y": 3},
]
case("images", image_points, [], archive=True, images=[
    {"label": "fixedImage", "file": "generated/tile.png", "screen": [41, 63]},
    {"label": "worldImage", "file": "generated/tile.png", "corners": [[2, 1], [5, 1]]},
    anchor_image,
    {"label": "backImage", "file": "generated/tile.jpg", "corners": [[-5, 1], None, [-4, 3]],
     "background": True},
    {"label": "animatedImage", "file": "generated/animated.png", "format": "gif",
     "corners": [[6, 0]], "centered": True},
])
case("images", image_points, image_edits, archive=True, images=[anchor_image])

case("object-scripts", ["A = (1, 2)", "check = false", "a = 2"],
     [{"action": "condition", "label": "A", "expression": "check"},
      {"action": "click_script", "label": "A", "text": "SetValue(a, 7)"},
      {"action": "object_script", "label": "A", "event": "UPDATE",
       "language": "GGBSCRIPT", "text": "SetValue(a, 8)"},
      {"action": "object_script", "label": "A", "event": "DRAG_END",
       "language": "JAVASCRIPT", "text": 'ggbApplet.setValue("a", 9);'},
      {"action": "object_script", "label": "A", "event": "EDITOR_KEY_TYPED",
       "language": "JAVASCRIPT", "text": 'ggbApplet.setValue("a", 10);'}],
     hidden=["check"])

corners = ["P = Vertex(art, n)", "Q = Corner(art, 2)",
           "R = Vertex(art, 3)", "S = Vertex(art, 4)",
           "T = Vertex(markerImage, 3)", "U = Vertex(fixedImage, 1)"]
for steps in ([], image_edits, image_edits + [
    mv("B", -3, 0), {"action": "set_number", "label": "n", "value": 5}
]):
    case("vertex-image", image_points + ["n = 1.5"], steps, archive=True,
         images=[
             {"label": "art", "file": "generated/tile.png", "corners": ["A", "B", "D"]},
             {"label": "markerImage", "file": "generated/tile.png", "corners": ["A"]},
             {"label": "fixedImage", "file": "generated/tile.png", "screen": [40, 60]},
         ],
         after_images=corners)

curve_intersections = ["A = (-2, 1)", "B = (2, 1)", "g = Line(A, B)",
                       "q = Curve(t, t^2, t, -2, 2)", "r = Curve(s, 1, s, -2, 2)",
                       "P = Intersect(g, q)", "Q = Intersect(q, r, -1.5, 0)"]
case("curve-intersections", curve_intersections, [])
case("curve-intersections", curve_intersections, [mv("A", -2, 0), mv("B", 2, 0)])

clip_paths = ["O = (0, 0)", "k = Circle(O, 2)", "A = (-4, 0)", "B = (4, 0)",
              "C = (4, 1)", "D = (-4, 1)", "p = PolyLine(A, B, C, D)",
              "s = Segment(A, B)", "q = IntersectPath(p, k)", "t = IntersectPath(k, s)"]
case("conic-clip", clip_paths, [])
case("conic-clip", clip_paths, [mv("O", 0, 2)])

case("implicit", ["a = 2", "p: x^3/a + y^3 = 1", "q: x^4 + y^4 = 2"], [])


def st(label, **properties):
    return {"action": "style", "label": label, **properties}


# Presentation properties of every exported kind, set through the reference
# application's own setters, for the export round trip. Every fixture has the
# hidden numbers `r`, `g`, `b` for dynamic colours, the boolean `show` for
# conditions and the text `note` for dynamic captions. `styled` gives an
# object one value of each property of the named groups; the values change
# from object to object.
STYLE_HELPERS = ["r = 0.25", "g = 0.5", "b = 0.75", "show = true", 'note = "Dynamic"']
PATTERNS = ["HATCH", "CROSSHATCHED", "CHESSBOARD", "DOTTED", "HONEYCOMB", "BRICK", "WEAVING"]
styled_objects = 0


def styled(label, groups, **extra):
    global styled_objects
    styled_objects += 1
    n = styled_objects
    words = groups.split()
    props = {}
    if "common" in words or "control" in words:
        props.update(
            color=[(40 * n) % 256, (70 * n + 30) % 256, (110 * n + 60) % 256],
            layer=1 + n % 9, fixed=True, auxiliary=True, selection_allowed=False,
            tooltip_mode=1 + n % 3,
            dynamic_color=["r", "g", "b"] + (["1 - r"] if n % 2 else []),
            color_space=1 + n % 2,
            # In both graphics views, or in the second one only.
            views=2 + n % 2, ordering=0.5 + n, dynamic_caption="note",
            breakpoint=True, algebra_label=False, fixed_size=True)
    if "common" in words:
        props.update(label_mode=[1, 2, 3, 9][n % 4], caption=f"Caption {n}",
                     label_visible=False, label_offset=[5 + n, -7 - n])
    if "line" in words:
        props.update(line=[[10, 15, 20, 30][n % 4], 2 + n % 11],
                     line_opacity=40 + (17 * n) % 200, line_hidden=2 * (n % 2))
    if "fill" in words:
        # Every pattern keeps its angle and distance; only the symbol fill
        # keeps a symbol.
        symbol = n % 2 == 0
        props.update(alpha=round(0.15 + 0.07 * (n % 10), 2),
                     fill=["SYMBOLS" if symbol else PATTERNS[n % 7], 15 * (4 + n % 5), 11 + n % 20],
                     inverse_fill=True)
        if symbol:
            props["fill_symbol"] = "\u2605"
    if "point" in words:
        props.update(point=[1 + n % 4 + 5, 1 + n % 9], show_trimmed=True)
    if "trace" in words:
        props["trace"] = True
    props.update(extra)
    steps = [st(label, **{k: v for k, v in props.items() if v is not None})]
    if "common" in words or "control" in words:
        steps.append({"action": "condition", "label": label, "expression": "show"})
    return steps


def style_case(script, steps, hidden=(), **options):
    case("styles", STYLE_HELPERS + script, [step for group in steps for step in group],
         hidden=["r", "g", "b", "show", "note"] + list(hidden), **options)


# Points and straight objects. A second object of each kind is hidden.
style_case([
    "A = (1, 2)", "B = (4, 1)", "C = (0, 4)", "l = Line(A, B)", "P = Point(l)",
    "l2 = PerpendicularLine(C, l)", "s = Segment(A, C)", "s2 = Segment(B, C)",
    "h = Ray(B, C)", "h2 = Ray(C, B)", "v = Vector(A, B)", "v2 = Vector(B, A)",
    "k = Circle(A, 2)", "Q = Intersect(l, k, 1)", "M = Midpoint(A, B)",
], [
    styled("A", "common point trace"),
    styled("P", "common point trace"),
    styled("Q", "common point trace"),
    [st("M", point=[3, 10], trace=True, label_mode=2)],
    styled("l", "common line trace"),
    styled("s", "common line trace", decoration=2, ends=["ARROW", "CIRCLE_OUTLINE"]),
    styled("h", "common line trace"),
    styled("v", "common line trace", head_style=1),
    [st("l2", line=[0, 13], line_opacity=255), st("s2", decoration=5)],
], hidden=["B", "l2", "s2", "h2", "v2"])

# Circles, conics and their parts.
style_case([
    "M = (0, 0)", "A = (4, 0)", "B = (0, 4)", "C = (-4, 0)", "k = Circle(M, A)",
    "k2 = Circle(M, 2)", "len = 9", "e = Ellipse(A, C, len)", "e2 = Ellipse(A, B, len)",
    "a = CircularArc(M, A, B)", "a2 = CircumcircularArc(A, B, C)",
    "d = CircularSector(M, A, B)", "d2 = CircumcircularSector(A, B, C)",
    "s = Semicircle(A, C)",
], [
    styled("k", "common line fill trace"),
    styled("k2", "line fill"),
    styled("e", "common line fill trace"),
    styled("e2", "line fill"),
    styled("a", "common line fill trace"),
    styled("a2", "line fill"),
    styled("d", "common line fill trace"),
    styled("d2", "line fill"),
    [st("s", alpha=0.1, line=[0, 9])],
], hidden=["len", "k2", "e2", "a2", "d2"])

# Numbers, sliders, angles and booleans. A visible number or angle cannot be
# fixed, so a hidden one carries that flag.
style_case([
    "A = (0, 0)", "B = (4, 0)", "C = (1, 3)", "a = Slider(-3, 3, 0.25)",
    "a2 = Slider(1, 5, 0.5)", "n = 4", "speed = 2", "w = Angle(A, B, C)",
    "w2 = Angle(C, B, A)", "t = (10 n)\u00b0", "check = Checkbox()", "flag = true",
    "lock = false", "pos = a > 2",
], [
    styled("a", "common line", fixed=None,
           slider={"position": [120, 80], "width": 150, "horizontal": False,
                   "fixed": True, "show_algebra": False},
           animation={"speed": "speed", "mode": 1}, knob_size=7.5),
    # The speed is arithmetic over the construction and the slider is playing.
    [st("a2", slider={"absolute": False, "position": [2, -3], "width": 4.5},
        animation={"step": "0.125", "speed": "speed / 4", "mode": 3, "playing": True},
        label_mode=9)],
    styled("n", "common"),
    styled("w", "common line fill", fixed=None, arc_size=45,
           emphasize_right_angle=False, decoration=2),
    [{"action": "angle_style", "label": "w", "value": 2},
     st("w2", arc_size=20, decoration=4, alpha=0.4, fixed=True),
     {"action": "angle_style", "label": "w2", "value": 1}],
    styled("check", "common", fixed=None, checkbox_fixed=True),
    styled("flag", "common", fixed=None),
    # A boolean with a condition cannot be fixed.
    [st("lock", fixed=True)],
], hidden=["speed", "n", "w2", "flag", "lock", "pos"])

# Functions, curves and loci.
style_case([
    "f(x) = x^2 - 2", "f2(x) = sin(x)", "j(x, y) = x + y", "j2(x, y) = x y",
    "c = Curve(t^2, t (t^2 - 1), t, -2, 2)", "c2 = Curve(t, t^3, t, -1, 1)",
    "A = (0, 0)", "B = (3, 0)", "C = (4, 2)", "p = PolyLine({A, B, C})",
    "P = Point(p)", "Q = (x(P), y(P)^2)", "path = Locus(Q, P)",
    "R = (y(P), x(P))", "path2 = Locus(R, P)",
], [
    styled("f", "common line trace"),
    styled("j", "common line fill"),
    styled("c", "common line trace"),
    styled("path", "common line trace"),
    [st("f2", line=[30, 1]), st("c2", line=[20, 12], line_opacity=30)],
], hidden=["f2", "j2", "c2", "path2"])

# Polygons, broken lines, lists and charts. A chart cannot be fixed.
style_case([
    "A = (0, 0)", "B = (4, 0)", "C = (1, 3)", "tri = Polygon(A, B, C)",
    "sq = Polygon(A, B, 4)", "open = PolyLine(A, B, C)", "open2 = PolyLine(C, A, B)",
    "nums = {1, 2, 3}", "pts = {A, B, (2, 2)}", "chart = PieChart({1, 2, 3})",
    "chart2 = PieChart({2, 5})",
], [
    styled("tri", "common line fill trace"),
    styled("sq", "line fill"),
    styled("open", "common line trace", ends=["SQUARE", "DIAMOND_OUTLINE"]),
    styled("nums", "common"),
    styled("pts", "common line fill point trace", fill=["SYMBOLS", 75, 12],
           fill_symbol="\u2665"),
    styled("chart", "common line fill", fixed=None),
    [st("open2", line=[15, 1])],
], hidden=["sq", "open2", "nums", "chart2"])

# Texts. Their own rounding leaves the whole numbers of `tally` and `total`
# as they are, so the kernel prints the same text.
style_case([
    "n = 3.14159265", "P = (2, 1)", 'title = "Styled title"',
    'value = "n = " + n', 'boxed = "Framed"', 'plain = "Plain"',
    "count = 4", 'tally = "count: " + count', 'total = "total: " + 31 count',
    'hiddenText = "Hidden"',
], [
    [{"action": "text_screen", "label": "title", "x": 40, "y": 60},
     {"action": "text_font", "label": "title", "latex": False, "serif": True,
      "size": 2, "style": 1}],
    styled("title", "control", background=[255, 240, 200, 255], auxiliary=False),
    [{"action": "text_world", "label": "value", "x": -2, "y": 3},
     {"action": "text_font", "label": "value", "latex": False, "serif": False,
      "size": 0.7, "style": 2},
     st("value", color=[160, 0, 0], background=[10, 20, 30, 128]),
     {"action": "text_anchor", "label": "boxed", "point": "P"},
     {"action": "text_font", "label": "boxed", "latex": True, "serif": True,
      "size": 1.4, "style": 3},
     st("boxed", layer=9, label_offset=[6, -4]),
     st("plain", color=[0, 0, 0]),
     st("tally", decimals=4),
     st("total", figures=3)],
], hidden=["n", "count", "hiddenText"])

# Buttons and input boxes.
style_case([
    "a = Slider(0, 8, 0.5)", "run = Button(\"Apply\")", "run2 = Button(\"Reset\")",
    "field = InputBox(a)", "empty = InputBox()",
], [
    styled("run", "control", background=[0, 90, 180, 255], caption="Go",
           label_visible=False),
    styled("field", "control", background=[230, 255, 230, 255], caption="Value",
           auxiliary=False, label_visible=False),
    [st("empty", tooltip_mode=2)],
], hidden=["run2", "empty"])

# A placed input box linked to a slider, a Boolean and editable text.
case("input-box", [
    "a = Slider(0, 8, 0.5)", "b = true", 'note = "x < y"',
    "field = InputBox(a)", "flag = InputBox(b)", "words = InputBox(note)",
    "empty = InputBox()",
], [
    st("field", label_offset=[124, 88], input_length=12, caption="Value"),
    st("flag", label_offset=[124, 128], input_length=8),
    st("words", label_offset=[124, 168]),
    st("empty", label_offset=[124, 208]),
    {"action": "set_number", "label": "a", "value": 3.5},
])

case("input-rounding", [
    "a = Slider(0, 8, 0.00001)", "fixedPlaces = InputBox(a)",
    "significantDigits = InputBox(a)",
], [
    {"action": "set_number", "label": "a", "value": 1.23456},
    st("fixedPlaces", decimals=4), st("significantDigits", figures=5),
])

case("canvas-sector", [
    pt("A", 0, 0), pt("B", 2, 0), pt("C", 0, 2),
    "s = CircularSector(A, B, C)", "shaded = CircularSector(A, B, C)",
], [
    st("s", alpha=0), st("shaded", alpha=0, fill=["HATCH", 45, 10]),
])

# Images.
style_case(image_points, [
    styled("art", "control", color=None, dynamic_color=None, color_space=None,
           auxiliary=False, caption="Logo"),
    [st("pinned", layer=1)],
], hidden=["pinned"], archive=True, images=[
    {"label": "art", "file": "generated/tile.png", "corners": ["A", "B", "D"], "alpha": 0.5},
    {"label": "pinned", "file": "generated/tile.png", "screen": [41, 63]},
])

# Styled objects that are undefined when the file is saved: the circle is
# dragged off the line, and the intersection with what depends on it goes.
style_case([
    "A = (0, 0)", "B = (4, 0)", "C = (2, 0.5)", "l = Line(A, B)", "k = Circle(C, 1)",
    "Q = Intersect(l, k, 1)", "s = Segment(A, Q)", "M = Midpoint(A, Q)",
], [
    styled("Q", "common point trace"),
    styled("s", "common line trace", decoration=3),
    styled("M", "common point trace"),
    [mv("C", 2, 5)],
])

# Implicit curves.
style_case([
    "p: x^3 + y^3 = 1", "q: x^4 + y^4 = 2",
], [
    styled("p", "common line trace"),
    [st("q", line=[20, 6], line_opacity=90)],
], hidden=["q"])

# Sliders whose value lies outside the interval the reference application
# gives a number that becomes visible (-5 to 5, an angle 0 to 360 degrees).
style_case([
    "n = Slider(0, 100, 1)", "m = Slider(-200, -100, 10)", "P = (n / 10, m / 100)",
], [
    [{"action": "set_number", "label": "n", "value": 30},
     {"action": "set_number", "label": "m", "value": -170},
     st("n", slider={"width": 150}, label_visible=False)],
])

# Dynamic colour channels and an animation step and speed whose inputs are
# undefined when the file is saved: the intersection `Q` is gone after the
# move and `sqrt(a)` has no value once `a` is negative.
style_case([
    "A = (0, 0)", "B = (4, 0)", "C = (2, 0.5)", "l = Line(A, B)", "k = Circle(C, 1)",
    "Q = Intersect(l, k, 1)", "a = 1", "P = (1, 2)", "n = Slider(0, 10, 1)",
], [
    [st("P", dynamic_color=["x(Q) / 10", "sqrt(a)", "b"], color_space=0),
     st("n", animation={"step": "sqrt(a)", "speed": "x(Q) + 1", "mode": 1})],
    [{"action": "set_number", "label": "a", "value": -1}, mv("C", 2, 5)],
], hidden=["a"])

# Pen strokes with presentation properties. The second stroke is hidden.
style_case([
    "s = PenStroke((0, 0), (1, 2), (3, 1), (4, 3))", "s2 = PenStroke((1, 1), (2, 2))",
], [
    styled("s", "common line trace", draw_arrows=True),
    [st("s2", line=[20, 9], line_opacity=60)],
], hidden=["s2"])

# Pen strokes: the file keeps the smoothed points with their segment codes,
# each number in five significant digits; a stroke without points is saved
# without them.
topic("strokes")
case("strokes", [
    "s = PenStroke((-3, 3), (4, 3), (2, 5))",
    "t = PenStroke((0, 0), (1, 1), (?, ?), (2, 0), (3, 1), (4, 0))",
    "u = PenStroke((1, 3))",
    "v = PenStroke()",
    "w = PenStroke((?, ?))",
    "q = PenStroke(" + ", ".join(f"({fmt(0.03 * i)}, {fmt(0.02 * i * i % 1.7)})" for i in range(14)) + ")",
], [])

# SlowPlot hides the source graph and plays a new slider from 0 to 1, again
# and again or once; the file keeps that state.
topic("slowplot")
case("slowplot", [
    "f(x) = sin(x)", "g = SlowPlot(f)", "A = (0, 0)", "B = (2, 1)", "l = Line(A, B)",
    "h = SlowPlot(l, false)", "k = SlowPlot(x^2, 0)",
], [])

topic("keptvertices")
case("keptvertices", [
    "n = 1", "U = (0, 0)", "A = If(n > 0, U)", "B = (2, 0)",
    "nv = 5", "p = Polygon(A, B, nv)",
], [{"action": "set_number", "label": label, "value": value}
    for label, value in [("n", 0), ("nv", 3), ("nv", 5)]])

topic("keptvalues")
case("keptvalues", [
    "a = 1", "l = If(a > 0, {{a, 2}}, {{a, 2}, {3, 4}})", "P = Point(l)",
], [{"action": "set_number", "label": "a", "value": value} for value in (0, 1)])
case("keptvalues", [
    "A = (0, 0)", "B = (3, 0)", "r = Distance(A, B)", "k = Circle(A, r)",
    "C = (-5, 1)", "D = (5, 1)", "g = Line(C, D)", "X = Intersect(g, k, 1)",
    "P = Intersect(k, k, 1)", "Q = Intersect(k, k, 2)",
], [mv("C", -5, 2)])

case("keptvalues", [
    "A = (0, 0)", "B = (3, 0)", "r = Distance(A, B)", "k = Circle(A, r)",
    "C = (-5, 1)", "D = (5, 1)", "g = Line(C, D)", "X = Intersect(g, k, 1)",
    "Q = Intersect(k, k, 2)", "P = Intersect(k, k, 1)",
], [mv("C", -5, 2)])

case("projective", ["A = (0, 1)", "B = (2, 1)", "l = Line(A, B)", "P = (1, 2)",
                    "g = Line(P, l)", "d = Direction(g)", "T = (2, 1)"],
     [{"action": "point_coords", "label": "P", "x": 2, "y": 4, "z": 2},
      {"action": "point_coords", "label": "T", "x": 2, "y": 1, "z": 0}])
case("projectiveoverflow", ["A = (0, 1)", "B = (2, 1)", "l = Line(A, B)", "P = (1, 2)",
                            "g = Line(P, l)", "d = Direction(g)", "T = (2, 1)"],
     [{"action": "point_coords", "label": "P", "x": 1e308, "y": 0, "z": 1e-6},
      {"action": "point_coords", "label": "T", "x": 2, "y": 1, "z": 0}])
case("projectiveoverflow", ["A = (0, 1)", "B = (2, 1)", "l = Line(A, B)", "P = (1, 2)",
                            "g = Line(P, l)", "d = Direction(g)", "T = (2, 1)", "q = y(P)"],
     [{"action": "point_coords", "label": "P", "x": 1e308, "y": 0, "z": 1e-6},
      {"action": "point_coords", "label": "T", "x": 2, "y": 1, "z": 0}])

# A reference witness for an edited construction, independently of the
# properties dialog that drives the same values in the desktop tests.
case("propertydialog", ["A = (2, 1)", "B = (4, 1)", "C = (2, 3)",
                        "s = Segment(A, B)", "a = Slider(0, 10)", "b = 2a"],
     [
         st("A", color=[219, 52, 86], point=[8, 2], label_mode=3,
            caption="Vertex", label_offset=[20, 15], selection_allowed=False,
            tooltip_mode=3, layer=2),
         st("s", line=[15, 7], line_opacity=128, ends=["ARROW", "CIRCLE"],
            decoration=2),
         {"action": "set_number", "label": "a", "value": 7},
         {"action": "slider_bounds", "label": "a", "min": "0", "max": "4"},
     ])

# Slider edits override the increment supplied to the command.
case("property-slider-step", ["a = Slider(0,10,1)"],
     [st("a", animation={"step": "2"}),
      st("a", line=[0, 4])])

# The element keeps its chosen algebra form and the reference's default head.
case("property-equation", ["A = (2, 1)", "B = (4, 1)",
                           "k = Circle(A, B)", "v = Vector(A, B)"],
     [{"action": "conic_style", "label": "k", "form": "PARAMETRIC"},
      st("A", label_offset=[60, 45]), st("v", head_style=0)])
case("element-properties", [
    "a = 3.5", "field = InputBox(a)", 'b = Button("Apply")',
], [
    {"action": "style", "label": "field", "font": [True, 1.5, 1],
     "symbolic": True, "content_serif": False, "text_align": "RIGHT",
     "temp_input": ["3 +", "3+"], "input_length": 14, "decimals": 3},
    {"action": "style", "label": "b", "font": [False, 1.25, 2],
     "button_position": [24, 45], "button_size": [120, 42]},
])
case("element-properties", ['L = {1.25, 2.5, 3.75}', 'M = {}'], [
    {"action": "style", "label": "L", "dropdown": 2, "font": [True, 1.25, 2],
     "decimals": 4},
    {"action": "style", "label": "M", "list_type": "point"},
])
case("element-properties", [
    "A = (1, 2)", "B = (4, 2)", "C = (3, 5)", "v = (2, 1)", "s = Segment(A, B)",
    "p = Polygon(A, B, C)", "n = Slope(Line(A, C))",
], [
    {"action": "style", "label": "A", "point_polar": True, "vertical_increment": "0.25"},
    {"action": "style", "label": "v", "vector_polar": True, "vector_start": "A"},
    {"action": "style", "label": "s", "outlying_intersections": True, "keep_type": True},
    {"action": "style", "label": "p", "mask": True},
    {"action": "style", "label": "n", "slope_triangle_size": 4},
])
case("element-properties", ["f(x) = x > 2", 't = Text("x^2", (2, 3), true, true)'], [
    {"action": "style", "label": "f", "show_on_axis": True,
     "simplify_coefficients": False, "table_column": 3, "line": [15, 5]},
    {"action": "style", "label": "t", "symbolic": True, "font": [True, 1.5, 2]},
])
case("element-properties", ["pie = PieChart({1, 2, 3})"], [
    {"action": "style", "label": "pie", "slice_color": [50, 70, 90]},
])

case("element-properties-extra", [
    "h(x, y) = x + y", "n = 2", "s = PenStroke((0, 0), (1, 2))",
], [
    {"action": "style", "label": "h", "surface_quality": True},
    {"action": "style", "label": "n", "spreadsheet_trace": True},
    {"action": "style", "label": "s", "split_parent": "originalStroke"},
])
case("element-raster-properties", image_points, [
    {"action": "style", "label": "anchoredImage", "interpolate": False},
], archive=True, images=[anchor_image])

case("property-review", ["L = {45°, 90°}", "chart = BarChart({2,3,4}, {2,3,4})",
                         "pie = PieChart({1, 2, 3})"], [
    {"action": "style", "label": "L", "angle_style": 2, "emphasize_right_angle": False},
    {"action": "style", "label": "chart", "bar_color": [255, 0, 0]},
    {"action": "style", "label": "pie", "bar_fill_type": "HATCH"},
])
case("property-review", ["A = (1, 2)", "v = (2, 1)"], [
    {"action": "style", "label": "v", "vector_start": "A"},
    {"action": "delete_and_run", "label": "A", "input": "A = (30, 40)"},
])
case("property-review", ["a = 3.5", "field = InputBox(a)", 'b = Button("Apply")'], [
    {"action": "widget_icon", "label": "field", "file": "tile.png"},
    {"action": "widget_icon", "label": "b", "file": "tile.png"},
], archive=True)

def load_xml(elements):
    return {"action": "load_xml", "xml":
            '<geogebra format="5.0"><construction>' + elements + '</construction></geogebra>'}


case("property-final", [], [load_xml(
    '<element type="angle" label="w"><value val="7"/>'
    '<allowReflexAngle val="false"/><angleStyle val="3"/></element>'
)])
case("property-final", ["A = (1, 2)", "B = (4, 2)", "C = (3, 5)", "v = (2, 1)",
                        "s = Segment(A, B)", "p = Polygon(A, B, C)", "n = Slope(Line(A, C))"], [
    {"action": "style", "label": "A", "point_polar": True, "vertical_increment": "0.25"},
    {"action": "style", "label": "v", "vector_polar": True, "vector_start": "A"},
    {"action": "style", "label": "s", "outlying_intersections": True, "keep_type": True},
    {"action": "style", "label": "p", "mask": True},
    {"action": "style", "label": "n", "slope_triangle_size": 4},
    {"action": "delete_and_undo", "label": "A"},
])
case("property-final", ["chart = BarChart({2,3,4}, {2,3,4})"], [
    {"action": "style", "label": "chart", "bar_color": [255, 0, 0], "bar_alpha": "0x1.0p-1"},
])
case("property-final", [], [load_xml(
    '<element type="boolean" label="b"><value val="true"/>'
    '<show object="true" label="true"/><labelOffset x="40" y="60"/>'
    '<absoluteScreenLocation x="90" y="110"/></element>'
    '<element type="numeric" label="n"><value val="2"/>'
    '<slider min="0" max="5" x="45" y="65" width="120" fixed="false" '
    'horizontal="true" showAlgebra="true" absoluteScreenLocation="true"/>'
    '<show object="true" label="true"/><absoluteScreenLocation x="95" y="115"/></element>'
)])


case("property-final", [], [load_xml(
    '<element type="point" label="P"><coords x="1" y="2" z="1"/>'
    '<incrementY val=" 0.25 * 2 "/></element>'
)])


case("property-final", [], [load_xml(
    '<element type="angle" label="r"><value val="7"/>'
    '<allowReflexAngle val="false"/><angleStyle val="2"/></element>'
    '<element type="angle" label="u"><angleStyle val="3"/><value val="7"/></element>'
    '<element type="angle" label="w"><angleStyle val="3"/><value val="7"/>'
    '<forceReflexAngle val="true"/><angleStyle val="3"/></element>'
)])


# Explicit caption-and-value on an object and a slider.
case("property-caption-value", ["A = (2, 1)", "a = Slider(0, 10)"], [
     st("A", label_mode=9, caption="Vertex"),
     st("a", label_mode=9, caption="Amount"),
     {"action": "set_number", "label": "a", "value": 4},
])

# The reference attaches drawArrow only to loci made by SlopeField.
case("slope-arrows", ["f(x) = 0", "field = SlopeField(f)"], [
    st("field", draw_arrows=True),
])

case("export-fixed-segment", ["A = (1, 1)", "s = Segment(A, 4)"], [])

case("export-inline-fixed-segment", ["s = Segment((1,1),4)"], [])
case("export-fill-row", ["FillRow(1,{7})"], [])
case("export-edited-fill", ["FillRow(1,{7})", "SetValue(A1,9)"], [])
case("export-moved-fill", ["FillRow(1,{(7,8)})", "SetCoords(A1,9,10)"], [])
case("export-ray-and-function",
     ["A = (1,2)", "B = (3,4)", "r = Ray(A,B)", "f(x,y)=x+y"], [],
     typed_snapshot=True)

case("export-limits", ["L = {1, 2}", "P = (2, 3)"], [
    st("P", point=[7, 2], vertical_increment="Length(L)"),
])
case("export-limits", ["A = (1, 2)", "B = (5, 4)", "v = (2, 1)"], [
    st("v", vector_start="((x(A) + x(B)) / 2, (y(A) + y(B)) / 2)"),
])
case("export-limits", [
    "bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})",
], [
    {"action": "bar_image", "label": "bars", "file": "bar.png"},
    {"action": "bar_image", "label": "pie", "file": "slice.jpg"},
], archive=True)

# Internal resources outside FillingPanelD's button menu. There are no
# pictures in this archive: a widget keeps the name of the resource itself.
case("export-limits", [], [load_xml(
    '<element type="button" label="b"><show object="true" label="true"/>'
    '<file name="/org/geogebra/common/icons/svg/web/toolIcons/mode_point.svg"/></element>'
    '<element type="textfield" label="field"><show object="true" label="true"/>'
    '<file name="/org/geogebra/common/icons/svg/web/matDesignIcons/fontawesome/copy.svg"/></element>'
)], typed_snapshot=True)

# The first asset stays in the archive for the image tool to insert separately.
case("export-raster-budget", ["bars = BarChart({2, 3, 4}, {2, 3, 4})"], [
    {"action": "bar_image", "label": "bars", "file": "candidate.jpg", "large": True},
    {"action": "bar_image", "label": "bars", "file": "bar.png", "large": True},
], archive=True)

case("export-point-increments",
     ["L = {2, 4, 8}", "P = (0, 1)", "Q = (0, 2)", "R = (0, 3)"], [
         st("P", vertical_increment="Length(L)"),
         st("Q", vertical_increment="Length(L) + 1"),
         st("R", vertical_increment="Sum(L)"),
     ])

# Load a braced subscript using the exact spelling in the saved construction.
case("export-point-increment-shadow", [], [{
    "action": "load_xml",
    "xml": (
        '<geogebra format="5.0"><construction>'
        '<expression label="L_{1}" exp="{2, 4, 8}"/><element type="list" label="L_{1}"/>'
        '<expression label="L" exp="{1, 2, 3}"/><element type="list" label="L"/>'
        '<element type="numeric" label="Length"><value val="7"/></element>'
        '<element type="point" label="P"><coords x="0" y="1" z="1"/>'
        '<incrementY val="Length[L]"/></element>'
        '<element type="point" label="Q"><coords x="0" y="2" z="1"/>'
        '<incrementY val="Length[L] + 1"/></element>'
        '<element type="point" label="R"><coords x="0" y="3" z="1"/>'
        '<incrementY val="Length[L_{1}]"/></element>'
        '<element type="point" label="S"><coords x="0" y="4" z="1"/>'
        '<incrementY val="Length[L] + Length[L_{1}]"/></element>'
        '</construction></geogebra>'
    ),
}])

# A numeric object named Sum coexists with the explicit saved list command.
case("export-point-increment-sum-shadow", [], [load_xml(
    '<expression label="L" exp="{2, 4, 8}"/><element type="list" label="L"/>'
    '<element type="numeric" label="Sum"><value val="7"/></element>'
    '<element type="point" label="P"><coords x="0" y="1" z="1"/>'
    '<incrementY val="Sum[L]"/></element>'
)])

# A turtle that moved, with a colour, speed and scripts of its own: the file has
# the place of the turtle and not its path.
case("turtle", ["a = 2", "T = Turtle()", "U = Turtle()", "TurtleForward(T, a)",
                "TurtleLeft(T, 90°)", "TurtleForward(T, 1.5)"],
     [{"action": "style", "label": "T", "color": [10, 200, 40], "layer": 2,
       "caption": "walker", "label_visible": True},
      {"action": "click_script", "label": "T", "text": "TurtleForward(T, a)"},
      {"action": "style", "label": "U", "fixed": True}])

# Pictures that fill objects.
case("fill-image", ["A = (1, 2)", "B = (4, 6)", "C = (5, 0)", "tri = Polygon(A, B, C)",
                    "k = Circle(A, 1)", "L = Dilate({k, tri}, 1)",
                    'go = Button("Go")', "T = Turtle()", "sector = CircularSector(A, B, C)"], [
    {"action": "fill_image", "label": "tri", "file": "tile.png"},
    {"action": "fill_image", "label": "k", "file": "photo.jpg"},
    {"action": "style", "label": "k", "alpha": 0.5, "inverse_fill": True},
    {"action": "fill_image", "label": "L", "file": "tile.png"},
    {"action": "fill_image", "label": "go", "file": "tile.png"},
    {"action": "fill_image", "label": "T", "file": "photo.jpg"},
    {"action": "fill_image", "label": "sector", "file": "tile.png"},
    {"action": "style", "label": "sector", "alpha": 0.0},
], archive=True)

# Data functions are expressions of a file.
case("datafunction", ["l = {1, 2, 4, 7}", "m = {3, 5, 1, 2}", "f = DataFunction(l, m)", "a = f(3)",
                      "g = DataFunction({0, 1}, {2, 3})", "h = DataFunction(l, m, 2 x)", "b = h(1.5)",
                      "e = DataFunction()"], [])

# Controls of the properties window: the forms of the equation of a ray,
# the form a line was typed in, square and diamond ends of segments, the
# line style of a list of segments, the script an input box runs when it
# changes, and a renamed point.
case("property-window", [
    "A = (0, 1)", "B = (1, 3)", "C = (2, 0)", "r = Ray(A, B)", "q = Ray(B, C)",
    "l: 2x + 3y = 6", "s = Segment(A, C)", "t = Segment(B, C)",
], [
    {"action": "line_style", "label": "r", "form": "GENERAL"},
    {"action": "line_style", "label": "q", "form": "EXPLICIT"},
    {"action": "line_style", "label": "l", "form": "USER"},
    st("s", ends=["SQUARE_OUTLINE", "SQUARE"]),
    st("t", ends=["DIAMOND_OUTLINE", "DIAMOND"]),
])
case("property-window", [
    "L = {Segment((0, 0), (1, 1)), Segment((1, 0), (2, 2))}", "a = 2",
    "field = InputBox(a)", "A = (1, 2)", "B = (3, 1)", "M = Midpoint(A, B)",
], [
    st("L", line=[20, 6], line_opacity=100),
    {"action": "object_script", "label": "field", "event": "EDITOR_KEY_TYPED",
     "language": "GGBSCRIPT", "text": "SetValue(a, 5)"},
    {"action": "rename", "label": "M", "name": "Mid"},
])
# The animation of a point on a path and the steps of a free point and a
# free vector, the label offset of an image, and the start point of a list.
case("property-window", image_points + ["c = Circle((0, 0), 2)", "P = Point(c)", "v = (2, 1)"], [
    st("P", animation={"step": "0.05", "speed": "3", "mode": 2, "playing": True}),
    st("A", animation={"step": "0.5"}),
    st("v", animation={"step": "0.2"}),
    st("art", label_offset=[12, -8]),
], archive=True, images=[
    {"label": "art", "file": "generated/tile.png", "corners": ["A", "B", "D"]},
])
case("property-window", [], [load_xml(
    '<element type="point" label="A"><show object="true" label="true"/>'
    '<coords x="1" y="2" z="1"/></element>'
    '<expression label="L" exp="{1, 2, 3}"/>'
    '<element type="list" label="L"><show object="true" label="true"/>'
    '<startPoint exp="A"/></element>'
)])
# Saved presentation the canvas paints: end styles 8 to 11, a slope
# triangle, a drop-down list, the styles of inequalities and pie charts and
# the labels of curves.
topic("painting")
case("painting", ["A = (0, 0)", "B = (4, 0)", "C = (0, 2)", "D = (4, 2)",
                  "s = Segment(A, B)", "t = Segment(C, D)"], [
    st("s", ends=["SQUARE", "SQUARE_OUTLINE"]),
    st("t", ends=["DIAMOND", "DIAMOND_OUTLINE"], line=[0, 9]),
])
case("painting", ["A = (1, 1)", "B = (3, 2)", "g = Line(A, B)", "m = Slope(g)"], [
    st("m", slope_triangle_size=2, alpha=0.5, fill=["HATCH", 45, 10],
       label_visible=True, label_mode=1),
])
case("painting", [], [load_xml(
    '<expression label="L" exp="{1.25, 2.5, 3.75}"/><element type="list" label="L">'
    '<show object="true" label="true"/><labelOffset x="40" y="60"/>'
    '<bgColor r="255" g="200" b="0" alpha="255"/><selectedIndex val="1"/>'
    '<comboBox val="true"/><font serif="false" sizeM="1.5" size="6" style="1"/></element>'
    '<expression label="M" exp="{1.25, 2.5, 3.75}"/><element type="list" label="M">'
    '<show object="true" label="true"/><labelOffset x="40" y="160"/>'
    '<selectedIndex val="1"/><comboBox val="true"/></element>'
)])
case("painting", ["g(x) = x < -1", "h(x, y) = x + y < 2", "pie = PieChart({1, 2, 3})"], [
    st("g", line=[15, 5], alpha=0.5, fill=["HATCH", 45, 10]),
    st("h", line=[20, 4], alpha=0.4, fill=["CROSSHATCHED", 30, 12]),
    st("pie", line=[15, 4], alpha=0.6),
])
case("painting", ["c = Curve(cos(t), sin(t), t, 0, 3)", "f(x) = x^2 / 4"], [
    st("c", label_visible=True, label_mode=1),
    st("f", label_visible=True, label_mode=1),
])

# Angle sliders: bounds typed in degrees as the slider tab takes them
# (`evaluateToNumeric`), the slider layout and the animation of an angle.
case("angle-slider", ["α = 30°", "β = 2α"], [
    {"action": "slider_bounds", "label": "α", "min": "0°", "max": "360°"},
    st("α", slider={"width": 150, "horizontal": False, "fixed": True, "blob_size": 7,
                    "absolute": False, "position": [2, -3]},
       animation={"step": "5°", "speed": "2", "mode": 1}),
])
case("angle-slider", ["α = Slider(0°, 180°, 15°)", "a = 3"], [
    {"action": "slider_bounds", "label": "α", "min": "-90°", "max": "a"},
    st("α", animation={"mode": 2, "playing": True}),
])
case("angle-slider", ["α = 45°"], [
    {"action": "slider_bounds", "label": "α", "min": "0.5", "max": "pi"},
    st("α", animation={"step": "0.1"}, slider={"width": 220}),
])
# The rounding of a dependent text decides how the numbers in it print
# (`GeoText.setPrintDecimals`, `setPrintFigures`); `plain` keeps the kernel's.
# `nested` takes `places4` as it is: a labelled text keeps its own rounding.
text_rounding = [
    "a = 3.14159", "b = 2.5", "c = 12345.678", "d = -0.004", "e = 0.125",
    "s = 0.1 + 0.2", "n = 123456789", "p = pi", "α = 30.12345°",
    "A = (1.23456, -7.891)", "L = {1.23456, 2.5, 100}",
    'plain = "a = " + a',
    'places0 = "a = " + a + ", b = " + b + ", c = " + c',
    'places4 = "a = " + a + ", b = " + b + ", c = " + c',
    'figures3 = "a = " + a + ", b = " + b + ", c = " + c + ", d = " + d',
    'exact = "e = " + e + ", s = " + s',
    'wide = "s = " + s',
    'point = "A = " + A',
    'list = "L = " + L',
    'angle = "α = " + α',
    'large = "p = " + p + ", n = " + n',
    'nested = places4 + " | " + b',
]
text_roundings = [
    st("places0", decimals=0), st("places4", decimals=4), st("figures3", figures=3),
    st("exact", decimals=2), st("wide", decimals=15), st("point", decimals=3),
    st("list", figures=2), st("angle", decimals=3), st("large", figures=3),
    st("nested", decimals=1),
]
case("text-rounding", text_rounding, text_roundings)
case("text-rounding", text_rounding, text_roundings + [
    {"action": "set_number", "label": "a", "value": 7.777777},
    {"action": "set_number", "label": "b", "value": -0.5},
])
# The rounding of the document prints the numbers of a text without its
# own (`StringTemplate.defaultTemplate` takes the kernel's formats, 16 wide);
# `own` keeps its rounding, and `TableText` shows what it does with either.
doc_rounding = [
    "a = 3.14159", "b = 2.5", "c = 12345.678", "d = -0.004", "e = 0.125",
    "s = 0.1 + 0.2", "n = 123456789", "p = pi", "α = 30.12345°",
    "A = (1.23456, -7.891)", "L = {1.23456, 2.5, 100}",
    "t = 0.000012345", "m = 1234567890123",
    'plain = "a = " + a + ", b = " + b + ", c = " + c + ", d = " + d',
    'exact = "e = " + e + ", s = " + s',
    'point = "A = " + A',
    'list = "L = " + L',
    'angle = "α = " + α',
    'large = "p = " + p + ", n = " + n',
    'small = "t = " + t + ", m = " + m',
    'own = "a = " + a + ", t = " + t',
    "command = Text(a)",
    "table = TableText({{a, b}, {c, d}})",
]
for rounding in ({"decimals": 0}, {"decimals": 4}, {"figures": 5}):
    case("text-docrounding", doc_rounding, [st("own", decimals=3)], rounding=rounding)
case("text-docrounding", doc_rounding, [
    st("own", figures=2),
    {"action": "set_number", "label": "a", "value": 7.777777},
], rounding={"figures": 3})

case("class-defaults", [
    "A = (0, 0)", "B = (2, 0)", "C = (0, 2)", "n = 2",
    "l = Line(A, B)", "s = Segment(A, B)", "P = Point(l)",
    "Q = Midpoint(A, B)", "p = Polygon(A, B, C)",
    "points = {(0, 0), (1, 2)}", "shapes = {p}", "empty = {}",
    "angle = Angle(B, A, C)", "f(x) = x^2", "g(x) = 2x",
    "curve1 = Curve(t, t^2, t, 0, 2)", "curve2 = Curve(t, t^3, t, 0, 2)",
    "h: x + y > 0", "v: x > 1",
    "surface(x, y) = x + y", "slider = Slider(0, 5)",
    "bars = BarChart({1, 2}, {2, 4})", "chart = PieChart({1, 3})",
    'go = Button("Go")', "field = InputBox(n)",
], [])
case("class-defaults", [], [{
    "action": "load_xml",
    "xml": """<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="1" y="2" z="1"/></element>
<expression label="f" exp="f(x) = x^2" type="function"/>
<element type="function" label="f"/>
<expression label="g" exp="g(x) = 2x" type="function"/>
<element type="function" label="g"/>
<expression label="h" exp="h(x, y) = x + y &gt; 0" type="inequality"/>
<element type="functionnvar" label="h"/>
</construction></geogebra>""",
}])
case("class-defaults", [
    "A = (0, 0)", "B = (4, 0)", "C = (0, 2)",
    "r = Ray(A, B)", "u = Vector(A, B)",
    "c = Circle(A, B)", "e = Ellipse(A, B, C)",
], [])
case("inline-path-list", [
    "A = (0, 0)", "B = (4, 0)", "C = (0, 4)", "D = (4, 4)",
    "s = Segment(A, B)", "t = Segment(C, D)",
    "P = Point({s, t})", "N = Point({3, 5})", "k = PathParameter(P)",
], [mv("P", 2, 4)])

# The styles of single bars and slices (ChartStyle). The first part and the last
# one count too, and a stick or step graph has one part for each of its rows.
def part(label, bar, **style):
    return {"action": "style", "label": label, "bar": bar, **style}


def filling(label, bar, edit, **controls):
    """An edit of the filling panel of the Style tab; bar 0 is the choice of all."""
    return {"action": "filling_edit", "label": label, "bar": bar, "edit": edit, **controls}


chart_kinds = [
    "bars = BarChart({2, 3, 4, 6}, {2, 0, 4, 1})", "pie = PieChart({1, 2, 3, 4})",
    "stick = StickGraph({1, 2, 3}, {2, 3, 1})", "step = StepGraph({1, 2, 4}, {2, 3, 1}, true)",
]
case("chart-parts", chart_kinds, [
    part("bars", 1, bar_color=[200, 10, 20], bar_alpha="0.3"),
    part("bars", 2, bar_fill_type="CHESSBOARD", bar_hatch=[0, 20]),
    part("bars", 4, bar_symbol="$", bar_fill_type="SYMBOLS", bar_alpha="1"),
    part("bars", 5, bar_color=[1, 2, 3]),
    part("pie", 1, bar_alpha="0"),
    part("pie", 4, bar_hatch=[45, 10], bar_fill_type="HATCH", bar_color=[10, 20, 30]),
    part("stick", 3, bar_color=[0, 0, 255]),
    part("step", 1, bar_color=[0, 255, 0]),
    part("step", 3, bar_color=[255, 0, 0], bar_alpha="0.7"),
])
case("chart-parts", ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})"], [
    {"action": "bar_image", "label": "bars", "bar": 1, "file": "first.png"},
    {"action": "bar_image", "label": "bars", "bar": 3, "file": "last.jpg"},
    part("bars", 3, bar_alpha="0.6"),
    {"action": "bar_image", "label": "pie", "bar": 3, "file": "last.jpg"},
    part("pie", 3, bar_alpha="1"),
], archive=True)
# The Style tab stores its opacity as a double and the reader as a float.
opacity_edits = [
    filling("bars", 1, "opacity", opacity=30), filling("pie", 3, "opacity", opacity=70),
]
two_charts = ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})"]
case("chart-parts", two_charts, opacity_edits)
case("chart-parts", two_charts, opacity_edits + [{"action": "reopen"}])
# Standard keeps the angle and the distance of the sliders, and symbols start with "$".
case("chart-parts", two_charts, [
    filling("bars", 1, "type", type="HATCH", angle=45, distance=10),
    filling("bars", 1, "angle_distance", type="HATCH", angle=60, distance=25),
    filling("bars", 2, "type", type="STANDARD", angle=45, distance=10),
    filling("bars", 3, "type", type="SYMBOLS", angle=45, distance=10),
    filling("pie", 1, "type", type="SYMBOLS", angle=45, distance=10),
    filling("pie", 1, "symbol", symbol="@"),
    filling("pie", 2, "type", type="BRICK", angle=90, distance=12),
])
# All bars: the parts lose their fill, their colour and opacity stay.
case("chart-parts", two_charts, [
    part("bars", 1, bar_color=[200, 10, 20], bar_alpha="0.5", bar_hatch=[45, 10],
         bar_fill_type="HATCH"),
    part("pie", 2, bar_alpha="0.5", bar_fill_type="SYMBOLS", bar_symbol="@"),
    filling("bars", 0, "opacity", opacity=80),
    filling("pie", 0, "type", type="WEAVING", angle=45, distance=10),
])
case("chart-parts", two_charts, [
    filling("bars", 2, "type", type="HATCH", angle=45, distance=10),
    filling("bars", 2, "image", file="bar.png"),
    filling("bars", 3, "opacity", opacity=40),
    filling("bars", 3, "image", file="bar.png"),
    filling("pie", 1, "image", file="slice.jpg"),
], archive=True)
# An undefined pie has no slice; the other charts keep the count of the last
# computation that went through their rows, also when a row is undefined.
undefined_charts = [
    "k = 1", "pie = PieChart({k, 2, 3})", "bars = BarChart({1, 2, 3}, {2, 3, 4}, k)",
    "stick = StickGraph(Sequence(i, i, 1, 3 - k), Sequence(i, i, 1, 2))",
    "nan = BarChart(Sequence(i, i, 1, 3 - k), Sequence(sqrt(k) i, i, 1, 3 - k), 1)",
]
undefined_parts = [
    part(label, bar, bar_color=[200, 10, 20])
    for label, bars in [("pie", [2]), ("bars", [1, 3]), ("stick", [1, 4]), ("nan", [1, 2, 4])]
    for bar in bars
]
undefined = {"action": "set_number", "label": "k", "value": -1}
case("chart-parts", undefined_charts, undefined_parts)
case("chart-parts", undefined_charts, undefined_parts + [undefined])
case("chart-parts", undefined_charts, undefined_parts + [undefined, {"action": "reopen"}])
case("chart-parts", undefined_charts, undefined_parts + [
    undefined, {"action": "reopen"}, {"action": "set_number", "label": "k", "value": 1},
])

# A chart that takes the label of another one takes its colours alone.
case("chart-parts", two_charts, [
    part("bars", 2, bar_color=[200, 10, 20], bar_alpha="0.5", bar_hatch=[45, 10],
         bar_fill_type="HATCH"),
    part("pie", 2, bar_color=[10, 20, 30], bar_alpha="0.5", bar_fill_type="BRICK"),
    {"action": "run", "input": "bars = StickGraph({1, 2, 3}, {2, 3, 4})"},
    {"action": "run", "input": "pie = BarChart({1, 2, 3}, {2, 3, 4})"},
])


def rerun(charts, lines):
    """Styles the second part of every chart in full and runs `lines`."""
    hatched = dict(bar_color=[200, 10, 20], bar_alpha="0.5", bar_hatch=[45, 10],
                   bar_fill_type="HATCH")
    styled = [part(line.split(" = ")[0], 2, **hatched) for line in charts]
    return styled + [{"action": "run", "input": line} for line in lines]


# The same line again: the chart stays as it is.
inputs = ["k = 2", "A = (1, 1)", "L = {2, 3, 4}", "M = {2, 3, 4}"]
again = ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})",
         "named = BarChart(L, {k, 3, 4})", "row = StickGraph(Sequence(i, i, 1, 3), {2, 3, 4})"]
case("chart-parts", inputs + again, rerun(again, again))
# Other constants in the place of constants: the chart stays and takes them.
# With a random number the same line stays the same definition.
drawn = "drawn = BarChart({2 + 0 random(), 3, 4}, {2, 3, 4})"
constants = ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})",
             "named = BarChart(L, {2, 3, 4})", "step = StepGraph({2, 3, 4}, {2, 3, 4}, true)",
             "wide = BarChart({1 + 1, sqrt(9), 4}, {2, 3, 4}, 1)", drawn]
case("chart-parts", inputs + constants + ["reader = bars + 1"], rerun(constants, [
    "bars = BarChart({2, 3, 4}, {2, 3, 9})", "pie = PieChart({1, 2, 5}, (1, 1))",
    "named = BarChart(L, {2, 3, 9})",
    "step = StepGraph({2, 3, 4, 5}, {2, 3, 4, 1}, false)",
    "wide = BarChart({2, abs(-3), 4}, {2, 3, 4}, 0.5)", drawn,
]))
# Another number of inputs, or inputs of other classes: a new chart.
numbers = ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})",
           "wide = BarChart({2, 3, 4}, {2, 3, 4}, 1)", "table = BarChart(0, 3, {2, 3, 4})"]
case("chart-parts", inputs + numbers + ["reader = bars + 1"], rerun(numbers, [
    "bars = BarChart({2, 3, 4}, {2, 3, 4}, 0.5)", "pie = PieChart({1, 2, 3}, (1, 1), 2)",
    "wide = BarChart({2, 3, 4}, {2, 3, 4}, 60\u00b0)",
    "table = BarChart({2, 3, 4}, {2, 3, 4}, 1)",
]))
# An input that is a labelled object in one of the two lines or depends on
# something, be it the algorithm of a command without a label: a new chart.
labelled = ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "named = BarChart(L, {2, 3, 4})",
            "other = BarChart(L, {2, 3, 4})", "mixed = BarChart({2, 3, 4}, {k, 3, 4})",
            "row = StickGraph(Sequence(i, i, 1, 3), {2, 3, 4})", "pie = PieChart({1, 2, 3})",
            "least = BarChart({Min(2, 5), 3, 4}, {2, 3, 4})",
            "chosen = BarChart({If(1 < 2, 2, 5), 3, 4}, {2, 3, 4})",
            "count = BarChart({Length({1, 2}), 3, 4}, {2, 3, 4})", drawn]
case("chart-parts", inputs + labelled, rerun(labelled, [
    "bars = BarChart(L, {2, 3, 4})", "named = BarChart({2, 3, 4}, {2, 3, 4})",
    "other = BarChart(M, {2, 3, 4})", "mixed = BarChart({2, 3, 5}, {k, 3, 4})",
    "row = StickGraph(Sequence(i, i, 1, 3), {2, 3, 9})", "pie = PieChart({1, 2, 3}, A)",
    "least = BarChart({Min(2, 5), 3, 4}, {2, 3, 9})",
    "chosen = BarChart({If(1 < 2, 2, 5), 3, 4}, {2, 3, 9})",
    "count = BarChart({Length({1, 2}), 3, 4}, {2, 3, 9})",
    "drawn = BarChart({2 + 0 random(), 3, 4}, {2, 3, 9})",
]))
# A chart that was another object in between has no styles.
two = ["bars = BarChart({2, 3, 4}, {2, 3, 4})", "pie = PieChart({1, 2, 3})",
       "hist = BarChart({2, 3, 4}, {2, 3, 4})"]
case("chart-parts", inputs + two, rerun(two, [
    "bars = 2 + 3", "pie = 2 + 3", "hist = Histogram({0, 1, 2}, {3, 4})", *two,
]))
# Constants that leave the chart undefined: it keeps the count of its rows.
case("chart-parts", ["bars = BarChart({2, 3, 4}, {2, 3, 4}, 1)"],
     rerun(["bars = BarChart({2, 3, 4}, {2, 3, 4}, 1)"],
           ["bars = BarChart({2, 3, 4}, {2, 3, 4}, -1)"]))
# A new chart keeps the colours beyond the parts it has, but not when another
# object reads it: the construction is built again from its file text then.
charts = ["read = BarChart({2, 3, 4}, {2, 3, 4}, k)", "some = BarChart({2, 3, 4}, {2, 3, 4})",
          "bars = BarChart({2, 3, 4}, {2, 3, 4}, k)", "thin = BarChart({2, 3, 4}, {2, 3, 4})"]
steps = [part(line.split(" = ")[0], 3, bar_color=[200, 10, 20]) for line in charts]
for undefined_chart, short_chart in [("read", "some"), ("bars", "thin")]:
    steps += [
        {"action": "set_number", "label": "k", "value": -1},
        {"action": "run", "input": f"{undefined_chart} = BarChart(L, {{2, 3, 4}}, k)"},
        {"action": "set_number", "label": "k", "value": 1},
        {"action": "run", "input": f"{short_chart} = BarChart({{2, 3}}, {{2, 3}}, 1)"},
        {"action": "run", "input": f"{short_chart} = BarChart({{2, 3, 4}}, {{2, 3, 4}}, 1)"},
    ]
case("chart-parts", inputs + charts + ["reader = read + some"], steps)
# Arguments that are commands or expressions of commands: the same line prints
# the same definition, also once the file was read again.
objects = ["f(x) = x^2", "A = (0, 0)", "B = (3, 0)", "k = 2"]
nested = ["area = BarChart({1, 2}, {Integral(f, 0, 1), Integral(f, 1, k)})",
          "wide = BarChart({2, 3, 4}, {2, 3, 4}, Distance(A, B))",
          "centred = PieChart({1, 2, 3}, Midpoint(A, B))",
          "mixed = PieChart({f(k), Distance(A, B), 2 Integral(f, 0, 1) + 1})",
          "flat = PieChart(Flatten({{Integral(f, 0, 1), 2}, {Distance(A, B)}}))"]
case("chart-parts", objects + nested, rerun(nested, nested))
reread = rerun(nested, nested)
reread.insert(len(nested), {"action": "reopen"})
case("chart-parts", objects + nested, reread)
# Another bound, operand or factor is another definition.
case("chart-parts", objects + nested, rerun(nested, [
    "area = BarChart({1, 2}, {Integral(f, 0, 1), Integral(f, 0, k)})",
    "wide = BarChart({2, 3, 4}, {2, 3, 4}, Distance(B, A))",
    "centred = PieChart({1, 2, 3}, Midpoint(B, A))",
    "mixed = PieChart({f(k), Distance(A, B), 3 Integral(f, 0, 1) + 1})",
    "flat = PieChart(Flatten({{Integral(f, 0, 1), 3}, {Distance(A, B)}}))",
]))
# The output of a command is no constant, whatever it reads. `nCr`, `nPr`,
# `BinomialCoefficient`, `Dot` and `Cross` make operations, which are.
commands = {"common": "CommonDenominator(1 / 2, 1 / 3)", "based": 'FromBase("11", 2)',
            "long": "Length((3, 4))", "chosen": "nCr(4, 2)", "summed": "Sum(2, x, 1, 3)",
            "dotted": "Dot((1, 2), (3, 1))", "crossed": "Cross((1, 2), (3, 1))",
            "binomial": "BinomialCoefficient(4, 2)", "permuted": "nPr(4, 2)",
            "column": "Column(B3)", "row": "Row(B3)", "missing": 'Object("ab")',
            "nocolumn": "Column(2)", "norow": "Row(2)"}
of_commands = [f"{name} = BarChart({{{call}, 17, 18}}, {{2, 3, 4}})"
               for name, call in commands.items()]
of_commands.append("kept = BarChart(KeepIf(a > 1, a, {1, 2, 3, 4}), {2, 3, 4})")
case("chart-parts", ["B3 = 5"] + of_commands, rerun(of_commands, [
    line.replace("{2, 3, 4})", "{2, 3, 9})") for line in of_commands
]))
# FillCells removes what its cells held, with the objects that read it.
filled = [f"{cell} = BarChart({{2, 3, 4}}, {{2, 3, 4}})" for cell in ("bars", "A1", "A2", "A3")]
case("chart-parts", filled + ["C2 = A2 + 1"], rerun(filled, [
    "FillCells(A1:A2, {5, 6})", "A1 = BarChart({2, 3, 4}, {2, 3, 4})",
    "FillCells(A3:A3, BarChart({2, 3, 4}, {1, 2, 3}))",
]))
# The name of a local variable is a part of the printed definition, as is the
# spelling of a constant.
local = {"squares": "Sequence({0}^2, {0}, 1, 3)", "kept": "KeepIf({0} > 1, {0}, L)",
         "zipped": "Zip({0} + 1, {0}, L)", "summed": "{{Sum({0}^2, {0}, 1, 3), 2}}",
         "iterated": "IterationList({0} + 1, {0}, {{1}}, 2)"}
of_locals = [f"{name} = PieChart({call.format('k')})" for name, call in local.items()]
of_locals.append("placed = PieChart({1, 2}, (1, 2))")
case("chart-parts", ["L = {2, 3, 4}"] + of_locals, rerun(of_locals, [
    *(f"{name} = PieChart({call.format('n')})" for name, call in local.items()),
    "placed = PieChart({1, 2}, (1, 1 + 1))",
]))
# A name that has got an object since is another input.
euler = ["pie = PieChart({1, e, 3})"]
case("chart-parts", euler, rerun(euler, ["e = 5", *euler]))
# Copy Visual Style between charts: each part the source has gives the colour
# it is drawn in, or none, and nothing else of its style.
def copy_styles(*pairs):
    return [{"action": "copy_style", "label": target, "from": source} for target, source in pairs]


case("chart-parts", [
    "pie = PieChart({1, 2, 3, 4})", "bars = BarChart({1, 2, 3}, {2, 3, 4})",
    "plain = BarChart({1, 2, 3, 4, 5}, {1, 1, 1, 1, 1})", "slices = PieChart({1, 1, 1, 1, 1})",
    "columns = BarChart({1, 2, 3, 4, 5}, {1, 2, 3, 2, 1})", "cleared = PieChart({3, 2, 1})",
    "stick = StickGraph({1, 2, 3}, {2, 3, 1})",
], [
    part("pie", 2, bar_color=[200, 10, 20], bar_alpha="0.3"),
    part("pie", 3, bar_hatch=[45, 10], bar_fill_type="HATCH"),
    part("bars", 1, bar_color=[10, 20, 30]),
    part("bars", 2, bar_alpha="0.5"),
    part("slices", 2, bar_alpha="0.7", bar_hatch=[0, 20], bar_fill_type="BRICK"),
    part("slices", 5, bar_color=[1, 2, 3]),
    part("columns", 1, bar_color=[4, 5, 6]),
    part("columns", 5, bar_color=[1, 2, 3]),
    part("cleared", 1, bar_color=[7, 8, 9]),
    part("cleared", 3, bar_color=[7, 8, 9], bar_alpha="0.2"),
    *(part("stick", bar, bar_color=[7, 8, 9]) for bar in (1, 2, 3)),
    *copy_styles(("slices", "pie"), ("columns", "pie"), ("cleared", "plain"), ("stick", "bars")),
])
# The count is the one of the last computation of the source, and a target gets
# the colours of parts it does not have yet.
case("chart-parts", [
    "k = 1", "n = 2", "gone = BarChart({1, 2, 3}, {2, 3, 4}, k)", "pie = PieChart({k, 2, 3})",
    "bars = BarChart({1, 2, 3}, {2, 3, 4})", "first = BarChart({1, 2, 3}, {1, 1, 1})",
    "second = BarChart({1, 2, 3}, {1, 2, 1})",
    "few = BarChart(Sequence(i, i, 1, n), Sequence(i, i, 1, n))",
], [
    part("gone", 3, bar_color=[200, 10, 20]),
    part("bars", 1, bar_color=[10, 20, 30]),
    part("bars", 3, bar_color=[40, 50, 60]),
    part("first", 1, bar_color=[7, 8, 9]),
    part("second", 1, bar_color=[7, 8, 9]),
    {"action": "set_number", "label": "k", "value": -1},
    *copy_styles(("first", "gone"), ("second", "pie"), ("few", "bars")),
    {"action": "set_number", "label": "n", "value": 3},
])

# What the canvas paints of the parts of charts, at 50 pixels a unit; the points
# whose colours are recorded are in cases/chart_pixels/inputs.json.
def picture(label, bar, file):
    return {"action": "bar_image", "label": label, "bar": bar, "file": file}


def outline(label, opacity=None, **style):
    """Outlines of four pixels, at the default opacity of 204 without another one."""
    style = {"line": [0, 8], "color": [153, 51, 0], **style}
    if opacity is not None:
        style["line_opacity"] = opacity
    return {"action": "style", "label": label, **style}


six_bars = "bars = BarChart({-5, -3, -1, 1, 3, 5}, {3, 3, 3, 3, 3, 3}, 1)"
case("chart-pixels", [six_bars, "pie = PieChart({1, 1, 1}, (-3, -3), 2)"], [
    outline("bars"),
    part("bars", 1, bar_color=[255, 0, 0], bar_alpha="0.5"),
    picture("bars", 3, "first.png"),
    picture("bars", 4, "first.png"), part("bars", 4, bar_alpha="0.4"),
    picture("bars", 5, "drawing.svg"),
    part("bars", 5, bar_alpha="0.6", bar_color=[0, 0, 255]),
    picture("bars", 6, "last.png"),
    part("bars", 6, bar_alpha="1", bar_color=[0, 0, 255]),
    outline("pie", 128),
    picture("pie", 1, "first.png"), part("pie", 1, bar_alpha="0.5"),
    picture("pie", 2, "first.png"),
], archive=True)
case("chart-pixels", [
    "stick = StickGraph({-5, -4, -3}, {3, 3, 3})",
    "step = StepGraph({-1, 1, 3, 5}, {1, 3, 1, 3}, true)",
    "row = StickGraph({-5, -4, -3}, {-3, -4, -5}, true)",
], [
    outline("stick"), outline("step"), outline("row", 128),
    part("stick", 1, bar_color=[255, 0, 0]), part("stick", 3, bar_color=[0, 0, 255]),
    part("step", 1, bar_color=[0, 160, 0]), part("step", 3, bar_color=[255, 0, 0]),
    part("row", 2, bar_color=[0, 0, 255]),
])
case("chart-pixels", [
    "hist = Histogram({-5, -4, -3}, {2, 3})", "box = BoxPlot(-3, 1, {-5, -3, -1, 1, 4})",
    "bars = BarChart({1, 3}, {2, 2}, 1)", "plain = BarChart({5}, {3}, 1)",
], [
    outline("hist", 128), outline("box", 128), outline("bars", 64),
    part("bars", 1, bar_color=[0, 0, 255]),
])
# The background of the object is under a hatch and a faded picture. The bars of
# `dense` are half a pixel wide.
case("chart-pixels", [
    "bars = BarChart({1, 3, 5}, {2, 2, 2}, 1)",
    "dense = Histogram(Sequence(-5 + k / 100, k, 0, 300), Sequence(2, k, 1, 300))",
], [
    outline("bars", background=[200, 255, 200, 255]), outline("dense", 128, line=[0, 4]),
    picture("bars", 1, "first.png"),
    picture("bars", 2, "first.png"), part("bars", 2, bar_alpha="0.5"),
    part("bars", 3, bar_fill_type="CHESSBOARD", bar_hatch=[0, 20], bar_alpha="0.5"),
], archive=True)

# A new chart or area has the default colour of polygons (70), not of numbers (50).
default_colors = [{"action": "default_style", "kind": kind, "color": color}
                  for kind, color in [(50, [0, 128, 0]), (70, [0, 0, 255])]]
drawn = ["f(x) = x^2", "g(x) = 2x", "l: y = 2x", "bars = BarChart({1, 2}, {2, 4}, 1)",
         "stick = StickGraph({1, 2}, {2, 4})", "step = StepGraph({1, 2}, {2, 4})",
         "hist = Histogram({0, 1, 2}, {3, 4})", "box = BoxPlot(1, 1, {1, 2, 3})",
         "area = Integral(f, 0, 1)", "between = IntegralBetween(f, g, 0, 1)",
         "sum = LowerSum(f, 0, 1, 4)", "slope = Slope(l)", "pie = PieChart({1, 2})"]
case("chart-defaults", drawn[:3], default_colors + [
    {"action": "run", "input": line} for line in drawn[3:]])
# Copy Visual Style between a number that is drawn and another object.
look = {"color": [200, 10, 20], "alpha": 0.5, "fill": ["HATCH", 30, 20]}
case("chart-defaults", [
    "A = (0, 0)", "B = (4, 0)", "C = (0, 4)", "q = Polygon(A, B, C)", "r = Polygon(C, B, A)",
    "s = Segment(A, C)", drawn[0], drawn[3], drawn[6], drawn[8],
    "other = BarChart({3, 4}, {2, 4}, 1)", "plain = BarChart({5, 6}, {2, 4}, 1)",
], [
    {"action": "style", "label": "q", **look}, {"action": "style", "label": "other", **look},
    {"action": "style", "label": "s", "color": [0, 128, 0]},
    *({"action": "copy_style", "label": target, "from": source} for target, source in [
        ("bars", "q"), ("area", "q"), ("hist", "s"), ("r", "other"), ("plain", "area")]),
])
# The hatch or the picture of a whole chart is under the styles of its bars.
case("chart-pixels", [
    "bars = BarChart({-5, -3, -1}, {3, 3, 3}, 1)", "chess = BarChart({1, 3, 5}, {3, 3, 3}, 1)",
    "hist = Histogram({-5, -4, -3}, {-3, -2})", "tiled = Histogram({1, 2, 3}, {-3, -2})",
], [
    outline("bars", alpha=0.5), {"action": "fill_image", "label": "bars", "file": "chart.png"},
    part("bars", 2, bar_color=[0, 0, 255], bar_alpha="0.9"),
    part("bars", 3, bar_fill_type="CHESSBOARD", bar_hatch=[0, 20]),
    outline("chess", alpha=0.5, fill=["CHESSBOARD", 0, 20]),
    part("chess", 2, bar_color=[0, 0, 255], bar_alpha="0.9"),
    picture("chess", 3, "chart.png"), part("chess", 3, bar_alpha="1"),
    outline("hist", alpha=0.5), {"action": "fill_image", "label": "hist", "file": "chart.png"},
    outline("tiled", alpha=0.5, fill=["CHESSBOARD", 0, 20]),
], archive=True)
# Bar charts, a histogram and a pie with an SVG picture have the colour of the object in every part.
vector = ["bars", "hist", "parts", "pie"]
case("chart-pixels", [
    "bars = BarChart({3}, {2}, 1)", "hist = Histogram({-5, -4, -3}, {2, 3})",
    "parts = BarChart({-1, 1}, {2, 2}, 1)", "pie = PieChart({1, 1, 1}, (-3, -3), 2)",
], [
    outline("bars", alpha=1), outline("hist", alpha=1),
    outline("parts", alpha=0.5), outline("pie", alpha=0.5),
    *({"action": "fill_image", "label": label, "file": "drawing.svg"} for label in vector),
    part("parts", 2, bar_color=[0, 160, 0], bar_alpha="0.9"),
    part("pie", 3, bar_color=[0, 160, 0], bar_alpha="0.9"),
], archive=True)
# A later bar covers an earlier one, with its background where it has a picture at 0.5.
# Two bars share a hatch in two colours.
case("chart-pixels", [
    "solid = BarChart({-4.5, -3.5}, {2, 2}, 2)", "hatched = BarChart({2, 1, 4.5}, {2, 2, 2}, 2)",
    "pictures = BarChart({-4.5, -3.5}, {-2, -2}, 2)",
], [
    outline("solid"), outline("hatched"), outline("pictures", background=[200, 255, 200, 255]),
    picture("solid", 1, "first.png"), part("solid", 1, bar_alpha="1"),
    part("solid", 2, bar_color=[0, 0, 255], bar_alpha="1"),
    part("hatched", 1, bar_fill_type="CHESSBOARD", bar_hatch=[0, 20], bar_alpha="0.5"),
    part("hatched", 2, bar_color=[0, 0, 255], bar_alpha="1"),
    part("hatched", 3, bar_fill_type="CHESSBOARD", bar_hatch=[0, 20], bar_alpha="0.5",
         bar_color=[0, 160, 0]),
    picture("pictures", 1, "first.png"), part("pictures", 1, bar_alpha="1"),
    picture("pictures", 2, "last.jpg"), part("pictures", 2, bar_alpha="0.5"),
], archive=True)
# Any object with an SVG picture has its own colour; two bars share a picture at two opacities.
opaque, faded = ["square", "disc", "area", "box"], ["square2", "disc2", "area2", "box2"]
case("chart-pixels", [
    "f(x) = 2", "square = Polygon((-5.5, 3.5), (-3.5, 3.5), 4)",
    "square2 = Polygon((-2.5, 3.5), (-0.5, 3.5), 4)",
    "disc = Circle((1.5, 4.5), 1)", "disc2 = Circle((4.5, 4.5), 1)",
    "area = Integral(f, -5.5, -3.5)", "area2 = Integral(f, -2.5, -0.5)",
    "box = BoxPlot(1, 0.5, {0.5, 0.8, 1.5, 2.2, 2.5})",
    "box2 = BoxPlot(1, 0.5, {3.5, 3.8, 4.5, 5.2, 5.5})",
    "pair = BarChart({-4.5, -1.5}, {-2, -2}, 2)",
], [
    *(outline(label, alpha=1) for label in opaque),
    *(outline(label, alpha=0.4) for label in faded),
    *({"action": "fill_image", "label": label, "file": "drawing.svg"} for label in opaque + faded),
    outline("pair"), picture("pair", 1, "first.png"), part("pair", 1, bar_alpha="1"),
    picture("pair", 2, "first.png"), part("pair", 2, bar_alpha="0.4"),
], archive=True)
# The dots of sticks and steps cover all their lines, also those of a later part.
case("chart-pixels", [
    "stick = StickGraph({-4, -4}, {1, 3})", "step = StepGraph({1, 3, 1}, {2, 2, 2}, false, 1)",
], [
    outline("stick"), outline("step"),
    part("stick", 2, bar_color=[0, 0, 255]), part("step", 2, bar_color=[0, 0, 255]),
])

# DrawBarGraph draws the right endpoints last, including at a tie.
# A graph with one row has no segment to make its drawable visible.
case("chart-pixels", [
    "left = StepGraph({-5, -3, -1}, {4, 4, 3}, false, -2)",
    "right = StepGraph({1, 3, 5}, {4, 4, 3}, false, 2)",
    "one = StepGraph({(-4, 1)}, false, -1)",
    "joined = StepGraph({(-2, 1)}, true, -2)",
    "solo = StickGraph({(2, 1)})",
    "same = StepGraph({(0, -2), (2, -2), (2, -4)}, true, -2)",
    "end = StepGraph({(-5, -4), (-3, -3), (-1, -2)}, true, 1)",
], [
    outline(label, line=[0, 14])
    for label in ["left", "right", "one", "joined", "solo", "same", "end"]
])

# Apply Template: the first file has changed default styles, and every other
# case applies it to objects, all of them or the selected ones.
def default_style(kind, **style):
    return {"action": "default_style", "kind": kind, **style}


def template_case(script, steps, selected=None, after=(), **options):
    apply = {"action": "apply_template", "file": "saved-template-001.ggb"}
    if selected:
        apply["selected"] = selected
    case("template", script, steps + [{"action": "reopen"}, apply] + [
        {"action": "run", "input": line} for line in after], **options)


flags = {"fixed": True, "auxiliary": True, "selection_allowed": False, "tooltip_mode": 2}
case("template", ["T = (0, 0)"], [
    default_style(10, color=[200, 30, 90], point=[8, 3], label_mode=2, **flags),
    default_style(11, color=[30, 90, 200], point=[7, 2]),
    default_style(12, color=[90, 200, 30], point=[6, 4], label_visible=False,
                  animation={"speed": "3", "mode": 1}),
    default_style(13, color=[90, 30, 200], point=[4, 6]),
    default_style(20, color=[180, 60, 0], line=[15, 9], line_opacity=120, label_mode=1, **flags),
    default_style(21, color=[0, 140, 70], line=[10, 7], decoration=3,
                  ends=["ARROW", "CIRCLE_OUTLINE"], outlying_intersections=True),
    default_style(23, color=[0, 90, 90], alpha=0.5, fill=["HATCH", 60, 20]),
    default_style(30, color=[70, 0, 140], line=[0, 8], head_style=1),
    default_style(40, color=[140, 70, 0], line=[20, 6], alpha=0.35, fill=["HATCH", 30, 25]),
    default_style(41, color=[0, 70, 140], line=[0, 3], alpha=0.6, inverse_fill=True),
    default_style(50, color=[10, 110, 60], line=[0, 12], alpha=0.3, label_mode=2,
                  slider={"width": 260, "horizontal": False, "fixed": True},
                  animation={"speed": "2", "mode": 3}, auxiliary=True),
    default_style(52, color=[110, 10, 60], line=[0, 4], alpha=0.45, arc_size=55, decoration=1,
                  emphasize_right_angle=False, angle_style=1, animation={"step": "2\u00b0"}),
    default_style(60, color=[60, 10, 110], line=[30, 6]),
    default_style(65, color=[120, 120, 0], alpha=0.2),
    default_style(70, color=[0, 120, 120], line=[0, 5], alpha=0.25,
                  fill=["CHESSBOARD", 45, 14]),
    default_style(80, color=[120, 0, 120], line=[10, 5]),
    default_style(100, color=[20, 40, 160], background=[250, 250, 180, 255],
                  font=[True, 1.4, 3], fixed=True, selection_allowed=False),
    default_style(110, alpha=0.4, selection_allowed=False),
    default_style(120, color=[160, 40, 20], checkbox_fixed=True, auxiliary=True),
    default_style(130, color=[40, 160, 20], point=[5, 1], label_mode=2),
], archive=True)
for styled_case in [c for c in cases if c["id"].startswith("saved-styles-")]:
    template_case(styled_case["script"], styled_case["steps"], archive="archive" in styled_case,
                  hidden=styled_case.get("hidden"), images=styled_case.get("images"))
points_and_lines = next(c for c in cases if c["id"] == "saved-styles-001")
template_case(points_and_lines["script"], points_and_lines["steps"],
              selected=["A", "P", "l", "s2"], hidden=points_and_lines["hidden"])


# One object of every kind with its first style, and one made after the template.
def of_every_kind(n):
    return [line.replace("#", str(n)) for line in [
        "A# = (1, 2)", "B# = (4, 1)", "C# = (0, 5)", "l# = Line(A#, B#)", "s# = Segment(A#, B#)",
        "h# = Ray(B#, A#)", "v# = Vector(A#, B#)", "k# = Circle(A#, 1)", "P# = Point(k#)",
        "R# = PointIn(k#)", "M# = Midpoint(A#, B#)", "z# = 2 + 3\u03af",
        "J# = (2; 45\u00b0)", "V# = Vector((1; 30\u00b0))",
        "d# = CircularSector(A#, B#, C#)", "e# = CircularArc(A#, B#, C#)", "n# = 4",
        "a# = Slider(0, 5)", "angle# = Slider(0\u00b0, 90\u00b0, 5\u00b0)", "w# = Angle(B#, A#, C#)",
        "f#(x) = x^2", "g#(x, y) = x y", "i#: x < y", "j#: x > 3", "q# = Polygon(A#, B#, C#)",
        "o# = PolyLine(A#, B#, C#)", "Q# = (x(P#), 3)", "L# = Locus(Q#, P#)", 't# = "text"',
        "b# = true", "m# = {1, 2}", "menu# = {1, 2, 3}", "c# = Curve(t, t^2, t, 0, 1)",
        "p#: x^3 + y^3 = 1", "u# = BarChart({1, 2}, {2, 4}, 1)", "y# = PieChart({1, 2})",
        'E# = Button("Go")', "I# = InputBox(n#)", "D# = {A#, B#}",
    ]]


template_case(of_every_kind(1), [st("menu1", dropdown=1)], after=of_every_kind(2), archive=True)

own_script = ["A = (1, 2)", "B = (4, 1)", "J = (2, 2)", "V = Vector((1, 2))", "l = Line(A, B)",
              "m = Slope(l)", "f(x) = x^2", "i: x > 3", "r = 1 / 2", "menu = {1, 2, 3}",
              "k = Circle(A, 2)", "P = Point(k)", "Q = (x(P), 3)", "L = Locus(Q, P)",
              "s = Segment(A, B)", "a = Slider(0, 5)", "field = InputBox(a)",
              "F = SlopeField(x)"]
own_steps = [
    st("J", point_polar=True, vertical_increment="0.5"), st("V", vector_polar=True),
    st("m", slope_triangle_size=3), st("f", simplify_coefficients=False),
    st("i", show_on_axis=True), st("r", symbolic=True), st("menu", dropdown=1),
    st("F", draw_arrows=True), st("s", keep_type=False, show_trimmed=True),
    st("a", knob_size=12, breakpoint=True, animation={"step": "0.5", "speed": "2", "mode": 1}),
    st("field", text_align="CENTER", input_length=30),
]
case("template", own_script, own_steps)
template_case(own_script, own_steps)
case("template", of_every_kind(1), [st("menu1", dropdown=1)], archive=True)

counted = ["A = (1, 2)", "B = A + (1, 1)", "n = 0"]
counting = [{"action": "object_script", "label": label, "event": "UPDATE",
             "language": "GGBSCRIPT", "text": text}
            for label, text in (("A", "SetValue(n, n + 1)"), ("B", "SetValue(n, 10 n)"))]
case("template", counted, counting + [{"action": "reopen"}])
template_case(counted, counting)

cornered = {
    "images": [
        {"label": label, "file": "generated/tile.png", "corners": corners}
        for label, corners in (("a", ["A"]), ("b", ["A", "B"]), ("d", ["A", None, "D"]),
                               ("f", ["A", "B", "D"]))
    ] + [
        {"label": "m", "file": "generated/tile.png", "corners": ["A"], "centered": True},
        {"label": "s", "file": "generated/tile.png", "screen": [41, 63]},
    ],
    "after_images": ["r = Rotate(a, 45°, D)", "t = Translate(b, Vector((1, 2)))",
                     "u = Dilate(d, 2, B)", "w = Rotate(f, 45°, D)"]
                    + [f"{label}{n} = Corner({label}, {n})"
                       for label in "abdfmsrtuw" for n in range(1, 5)]
                    + ["l = Line(b1, b2)"],
}
case("template", image_points, [{"action": "reopen"}], archive=True, **cornered)
template_case(image_points, [], archive=True, **cornered)
# an image without a file has no size once it is read again
case("template", image_points, cases[-1]["steps"] + [{"action": "reopen"}], archive=True,
     **cornered)
template_case(image_points, [], selected=["r", "u"], archive=True, **cornered)

# SetImage before the template, and after it from and to images that lost
# their picture.
filled = ["A = (0, 0)", "B = (4, 0)", "D = (0, 3)"] + [
    f"q{n} = Polygon(({n}, 5), ({n + 1}, 5), ({n}, 6))" for n in range(1, 5)]
pictures = {
    "images": [
        {"label": label, "file": f"generated/{file}", "corners": [corner]}
        for label, file, corner in (("p", "tile.png", "A"), ("k", "tile.png", "B"),
                                    ("o", "photo.jpg", "D"))
    ],
    "after_images": ["SetImage(p, o)", "SetImage(q1, p)"],
}
case("template", filled, [{"action": "reopen"}], archive=True, **pictures)
template_case(filled, [], selected=["p", "k"], archive=True, **pictures,
              after=["SetImage(q2, p)", "SetImage(q3, k)", "SetImage(q1, k)",
                     "SetImage(k, o)", "SetImage(q4, k)"])

# Files that are opened again: images of polygons and polylines.
points = ["A = (0, 0)", "B = (4, 0)", "C = (3, 2)", "D = (1, 5)", "E = (6, 3)"]
images = [f"{label} = {command}" for label, command in (
    ("m", "Mirror({}, g)"), ("n", "Mirror({}, D)"), ("o", "Rotate({}, a, D)"),
    ("r", "Translate({}, v)"), ("s", "Dilate({}, k, D)"), ("u", "Shear({}, g, k)"),
    ("w", "Stretch({}, g, k)"), ("am", "ApplyMatrix(M, {})"))]
inputs = ["g = Line(D, E)", "v = Vector(A, E)", "a = 40°", "k = 2", "M = {{1, 2}, {0, 1}}"]
for source in ("Polygon(A, B, C)", "Polygon(A, B, 4)", "PolyLine(A, B, C)"):
    case("openfiles", points + inputs + [f"p = {source}"]
         # a polyline has no shear and no stretch
         + [line.format("p") for line in images if source.startswith("Polygon") or line[0] not in "uw"],
         [{"action": "reopen"}])
case("openfiles", points + inputs + [
    "p = Polygon(A, B, C)", "m = Mirror(p, g)", "n = Mirror(m, D)", "q = Translate(n, v)",
    "F = Midpoint(A', B')", "t = Area(q)"],
     [{"action": "rename", "label": "B'", "name": "Z"}, {"action": "reopen"},
      mv("C", 2, 4)])

# Functions typed as an equation, and a line and a parabola typed alike.
case("openfiles", ["a = 2", "h(x) = a x^2"] + [
    line for n, body in enumerate(("sin(x)", "1 / (x + 0.3)", "x^3 - x", "x^2", "a x", "a x + sin(x)", "h(x)",
                                   "x^a"), 1)
    for line in (f"f_{n}: y = {body}", f"P_{n} = Point(f_{n})")],
     [{"action": "reopen"}, {"action": "set_number", "label": "a", "value": 3}])

# One named point of an intersection that has room for two: the segment meets
# the circle in its first or second point, touches it or misses it. Opening
# gives the name to a point that is there, also when the file has it undefined.
grow = [mv("A", -5, 0), mv("B", 5, 1)]
reopen = [{"action": "reopen"}]
for start, end, steps in (
        ((0, 0), (5, 0), reopen), ((0, 0), (-5, 0), reopen), ((-3, 2), (5, 2), reopen),
        ((3, 0), (5, 1), reopen), ((0, 0), (5, 0), grow + [mv("A", 0, 0)] + reopen),
        ((0, 0), (5, 0), reopen + grow), ((3, 0), (5, 1), reopen + grow)):
    case("openfiles", ["c: x^2 + y^2 = 4", pt("A", *start), pt("B", *end), "s = Segment(A, B)",
                       "P = Intersect(s, c)", "M = Midpoint(P, A)"], steps)

# Conics that were dragged: the file has only their matrix.
for equation, x, y in (("x^2 + 2 y^2 = 4", 1, -2), ("x^2 - y^2 = 1", -1, 0.5),
                       ("(x - 1)^2 + y^2 = 4", 2, 1), ("y = x^2", 1, 3)):
    case("openfiles", [f"c: {equation}", "P = Point(c)", "t = Tangent(P, c)", "C = Center(c)"],
         [{"action": "translate", "label": "c", "x": x, "y": y}] + reopen)

# Free objects without a value.
undefined = ["A = (1, 2)", "B = (3, 0)", "v = (1, 2)", "g: x + y = 1", "h: y = 0", "a = 30°",
             "L = {1, 2}", "c: x^2 + y^2 = 4", "M = Midpoint(A, B)", "w = 2 v", "P = Intersect(g, h)",
             "b = 2 a", "s = Sum(L)", "C = Center(c)", "t = Line(A, B)"]
undefine = [{"action": "run", "input": f"SetValue({label}, ?)"} for label in "AvgaLc"]
case("openfiles", undefined, undefine)
case("openfiles", undefined, undefine + reopen)
case("openfiles", undefined, undefine + reopen
     + [{"action": "run", "input": "SetValue(A, (5, 4))"}, mv("A", 7, 2)] + reopen)

# Buttons in the reference view: size, font, colours, picture and caption text.
def button(label, x, y, font=(False, 1, 0), **style):
    return st(label, button_position=[x, y], font=list(font), **style)


names = ["half", "plain", "large", "double", "quad", "bold", "italic", "serif", "both",
         "small", "fixed", "tight", "tinted", "image", "bare", "empty", "long", "lines"]
case("button-look", [f'{name} = Button("Go")' for name in names], [
    button("half", 20, 20, (False, 0.5, 0)), button("plain", 20, 60),
    button("large", 20, 110, (False, 1.4, 0)), button("double", 20, 160, (False, 2, 0)),
    button("quad", 20, 220, (False, 4, 0)), button("small", 20, 300, (False, 0.7, 0)),
    button("bold", 120, 20, (False, 1, 1)), button("italic", 120, 60, (False, 1, 2)),
    button("serif", 120, 110, (True, 1, 0)), button("both", 120, 160, (True, 2, 3)),
    button("fixed", 220, 20, button_size=[120, 40]),
    button("tight", 220, 80, (False, 4, 0), button_size=[60, 30]),
    button("tinted", 220, 130, background=[90, 180, 240, 255], color=[200, 0, 0]),
    button("image", 220, 200), {"action": "fill_image", "label": "image", "file": "chart.png"},
    button("bare", 340, 200, caption=""),
    {"action": "fill_image", "label": "bare", "file": "chart.png"},
    button("empty", 340, 300, caption=" "), button("lines", 220, 300, caption="Go\nOn"),
    button("long", 20, 400, caption="A caption of a button that is longer than others"),
], archive=True)
# A text object is the caption of a button; it is renamed or deleted.
case("button-look", [
    "n = Slider(0, 9, 1)", 'words = "Step " + n', 'gone = "gone"', 'left = "left"',
    *(f'{name} = Button("Go")' for name in ["b", "c", "d"]),
], [
    button("b", 20, 20, dynamic_caption="words"), button("c", 20, 80, dynamic_caption="gone"),
    button("d", 20, 140, dynamic_caption="left"),
    {"action": "set_number", "label": "n", "value": 7},
    {"action": "rename", "label": "words", "name": "text"},
    {"action": "run", "input": "Delete(left)"},
])
# Every region and every member of a list is drawn: five half planes with
# three discs, areas between curved borders, and long lists.
topic("drawall")
case("drawall", [
    "corner(x, y) = x + y > 9", "low(x, y) = x - y > 9", "left(x, y) = x + y < -9",
    "side(x) = x < -5", "top(y) = y > 5",
    "one(x, y) = (x + 2)^2 + y^2 < 1", "two(x, y) = x^2 + y^2 <= 1",
    "three(x, y) = (x - 2)^2 + y^2 < 1",
], [])
for region in ("x^2 + y^2 < 9 && y > x^2 - 1", "x^2 + y^2 < 9 && x^2 + y^2 > 4",
               "y > x^2 && y < 4 - x^2", "y > sin(x) && y < cos(x)"):
    case("drawall", [f"region(x, y) = {region}"], [])
case("drawall", [
    "circles = Sequence(Circle((k - 5.5, 4), 0.4), k, 1, 10)",
    "q: x^2 + 2 y^2 = 0.16",
    "ellipses = Sequence(Translate(q, Vector((k - 5.5, 2))), k, 1, 10)",
    "arcs = Sequence(Semicircle((k - 5.1, 0), (k - 5.9, 0)), k, 1, 10)",
    "c = Curve(0.4 cos(t), 0.4 sin(t), t, 0, 5)",
    "curves = Sequence(Translate({c}, Vector((k - 5.5, -2))), k, 1, 10)",
    "graphs = Sequence(x / 100 - 3 - k / 4, k, 1, 10)",
    "points = Sequence((k / 30 - 5, 5.5), k, 1, 300)",
], [])
# Every line type and thickness at a stick upwards and a bar downwards, then the
# paths of the other charts and the dots of the step graphs.
strokes = [(kind, thickness) for kind in (0, 10, 15, 20, 30) for thickness in (1, 4, 9)]
sticks = [(f"stick{n}", f"bar{n}", (n - 7) * 0.76) for n in range(len(strokes))]
case("drawall", [line for stick, bar, x in sticks for line in (
    f"{stick} = StickGraph({{{x:.2f}}}, {{4}})", f"{bar} = BarChart({{{x:.2f}}}, {{-4}}, 0.4)",
)], [
    outline(label, 255, line=list(stroke))
    for stroke, names in zip(strokes, sticks) for label in names[:2]
])
case("drawall", [
    "row = StickGraph({4, 5}, {-5, -4}, true)", "joined = StepGraph({-5, -3, -1}, {3, 5, 4}, true)",
    *(f"step{n} = StepGraph({{{n} - 0.5, {n} + 0.3}}, {{3, 5}}, true, {n - 3})" for n in range(1, 6)),
    "jump = StepGraph({-5, -3, -1}, {1, 2, 1}, false, 2)",
    "hist = Histogram({-5, -4, -3, -1}, {-3, -1, -4})", "box = BoxPlot(-2, 0.8, {1.4, 2, 2, 2.6, 2.6, 3, 3.4, 5.8}, true)",
    "dots = DotPlot({1, 1, 2, 3, 3})", "normal = NormalQuantilePlot({1, 2, 3, 4})",
], [
    outline("row", 255, line=[15, 9]), outline("joined", 255, line=[30, 8]),
    *(outline(f"step{n}", 255, line=[10, 4 + n]) for n in range(1, 6)),
    outline("jump", 255, line=[20, 6]), outline("hist", 255, line=[10, 4]),
    outline("box", 255, line=[30, 4]),
])
# What the properties window sets on numbers that are drawn, on a plain number
# and on a Boolean value.
drawn_numbers = ["f(x) = x^2", "l: y = 2x", "bars = BarChart({1, 2}, {2, 4}, 1)",
                 "area = Integral(f, 0, 1)", "slope = Slope(l)"]
others = ["n = 5", "d = n + 1", "b = true", "c = n > 1"]
case("window-look", ["show = true"] + drawn_numbers + others, [
    step for n, label in enumerate(["bars", "area", "slope"]) for step in [
        st(label, line=[15, 3 + n], line_opacity=100, layer=2 + n, label_visible=True,
           label_mode=3, caption="Shown", selection_allowed=False, tooltip_mode=1 + n,
           dynamic_color=["0.25", "0.5", "0.75", "0.5"], color_space=1, views=2),
        {"action": "condition", "label": label, "expression": "show"}]
] + [
    st("n", layer=3, label_visible=True, label_mode=1, caption="Plain", selection_allowed=False,
       tooltip_mode=2),
    st("d", caption="Computed", selection_allowed=False),
    st("b", layer=3, label_visible=True, label_mode=3, caption="Box", selection_allowed=False,
       tooltip_mode=2),
    st("c", layer=3, caption="Compared", selection_allowed=False, tooltip_mode=2),
])
case("window-look", drawn_numbers + others, [st("n", label_visible=True)],
     hidden=["bars", "area", "slope"])

# Copy Visual Style takes the picture, the layer, and the hatch whatever its
# angle and distance are.
triangles = ["A = (0, 0)", "B = (4, 0)", "C = (0, 4)"] + [
    f"{name} = Polygon(A, B, C)" for name in ("q", "r", "s", "t", "u", "v")]
case("copy-look", triangles + [
    "bars = BarChart({1, 2}, {2, 4}, 1)", "plain = BarChart({5, 6}, {2, 4}, 1)",
    "k = Slider(0, 5)", "seg = Segment(A, B)",
], [
    {"action": "fill_image", "label": "q", "file": "tile.png"},
    st("q", alpha=0.5, layer=4),
    st("s", fill=["CROSSHATCHED", 200, 80], alpha=0.5),
    st("t", inverse_fill=True), st("u", layer=3),
    {"action": "fill_image", "label": "v", "file": "photo.jpg"},
    st("v", fill=["STANDARD", 45, 10]),
    *copy_styles(("r", "q"), ("bars", "q"), ("t", "s"), ("plain", "s"), ("u", "v"),
                 ("k", "q"), ("seg", "q")),
])
case("copy-look", triangles, [
    {"action": "fill_image", "label": "q", "file": "tile.png"},
    {"action": "fill_image", "label": "s", "file": "photo.jpg"},
    st("t", fill=["SYMBOLS", 45, 10], fill_symbol="@"),
    *copy_styles(("r", "q"), ("s", "q"), ("t", "q"), ("q", "u")),
    {"action": "delete_and_run", "label": "q", "input": "D = (1, 1)"},
])
# The colour of a number is written only once it was chosen for it.
case("copy-look", ["n = 5", "m = 6", "o = 7", "a = Slider(0, 5)", "b = Slider(0, 5)",
                   "w = 30°", "v = 40°", "A = (1, 2)"], [
    st("n", color=[10, 110, 60]), *copy_styles(("m", "n"), ("o", "a"), ("w", "n"), ("v", "o")),
    *copy_styles(("n", "A"), ("b", "m")),
])
sliders = [f"{name} = Slider(0, 5)" for name in "abdh"]
case("copy-look", sliders + ["w = 30°", "v = 40°"], [
    {"action": "reopen"},
    {"action": "apply_template", "file": "saved-template-001.ggb",
     "selected": ["a", "d", "h", "w", "v"]},
    st("d", color=[10, 20, 30]), st("v", color=[10, 20, 30]),
    st("h", dynamic_color=["0.25", "0.5", "0.75"]),
    *copy_styles(("b", "a")),
])

# Objects of every kind made under changed default styles, and under those of
# the program. A number with dynamic colours only.
changed = next(c for c in cases if c["id"] == "saved-template-001")["steps"]
conics = ["K1: x^2 + 2y^2 = 4", "S1: x^2 + y^2 = 4"]
case("new-look", ["T = (0, 0)"], changed + [
    default_style(20, line_hidden=2), default_style(21, line_hidden=2, line_opacity=77),
    default_style(40, line_hidden=0), default_style(41, line_hidden=2, line_opacity=133),
    default_style(70, line_hidden=0, line_opacity=133), default_style(130, line_hidden=2),
    default_style(50, line_hidden=2, line_opacity=133),
] + [{"action": "run", "input": line} for line in of_every_kind(1) + conics])
case("new-look", of_every_kind(1) + conics, [])
case("new-look", ["n = 4", "m = n + 1", "a = Slider(0, 5)"], [
    st("n", dynamic_color=["0.25", "0.5", "0.75"]),
    st("m", dynamic_color=["0.25", "0.5", "0.75", "0.5"], color_space=1),
    st("a", dynamic_color=["0.25", "0.5", "0.75"]),
])

# A dynamic colour is independent of the flag GeoNumeric uses
# when deciding whether to save any colour at all.
case("new-look", [
    "n = 4", "m = n + 1", "k = 4", "a = Slider(0, 5)", "b = 45°",
    "g = b * 2", "w = Angle((1, 0), (0, 0), (0, 1))",
    "h = BarChart({1, 2, 3}, 1)", "p = 5", "t = 6", "j = 7",
], [
    st("k", color=[10, 110, 60]), st("p", color=[0, 0, 0]),
] + [
    st(label, dynamic_color=["0.25", "0.5", "0.75"])
    for label in ["n", "m", "k", "a", "b", "g", "w", "h", "p", "t", "j"]
] + [
    st("t", color=[160, 30, 40]), st("j", alpha=0.5),
])

# What an object keeps after a template when it is defined again, gets the same
# colour or another opacity, and the same definitions under the program's styles.
template = {"action": "apply_template", "file": "saved-template-001.ggb"}


def run(*lines):
    return [{"action": "run", "input": line} for line in lines]


case("new-look", [
    "n = 4", "m = n + 1", "k = 8", "a = Slider(0, 5)", "b = 45°",
    "p = 10", "q = 6", "s = 12", "t = 15", "w = Slider(0, 5)",
    "v = 14", "d = 18",
], run(
    'SetColor(k, "#0A6E3C")',
    "SetDynamicColor(n, 0.25, 0.5, 0.75)",
    "SetDynamicColor(m, 0.25, 0.5, 0.75)",
    "SetDynamicColor(k, 0.25, 0.5, 0.75)",
    "SetDynamicColor(a, 0.25, 0.5, 0.75)",
    "SetDynamicColor(b, 0.25, 0.5, 0.75)",
    "SetDynamicColor(p, 0.25, 0.5, 0.75)",
    'SetColor(p, "#0A6E3C")',
    'SetColor(v, "#0A6E3C")',
) + copy_styles(("q", "n"), ("s", "k"), ("t", "a"), ("w", "n"), ("v", "m"), ("d", "b")))

case("new-look", [
    "P = (1, 1)", "b = 10", "f(x) = sin(x)", "Roots(f, 1, b)",
    "c = Circle((0, 0), 1)", "Q = Point(c)", "v = Vector((1, 1))",
    "l = {1, 2}", "A1 = 3", "B1 = 3", "D1 = b + 1", "m = 3", "s = b + 1",
    "n = 4", "k = 5", "w = Slider(0, 5)",
], run(
    "SetDynamicColor(A1, x(B) / 10, 0, 0)",
    "SetDynamicColor(B1, 0.25, 0.5, 0.75)",
    "SetDynamicColor(D1, x(Q) / 10, 0, 0)",
    "SetDynamicColor(m, x(B) / 10, 0, 0)",
    "SetDynamicColor(s, x(Q) / 10, 0, 0)",
    "SetDynamicColor(n, b / 10, 0, 0)",
    "SetDynamicColor(k, 1, 0, 0)",
    "SetDynamicColor(w, x(B) / 10, 0, 0)",
))

# The colour decision must also survive one XML read before editing.
case("new-look", [
    "A1 = 30°", "B1 = 3", "C1 = 4", "D1 = 5", "a = Slider(0, 5)",
    "s = Slider(0, 5)", "m = 5", "q = 5", "n = 2", "p = 6", "t = 9",
], [{"action": "reopen"}] + run(
    "SetDynamicColor(A1, 0.25, 0.5, 0.75)",
    "SetDynamicColor(B1, 0.25, 0.5, 0.75)",
    "SetDynamicColor(C1, 0.25, 0.5, 0.75)",
    'SetColor(C1, "#0A6E3C")',
    "SetDynamicColor(m, 0.25, 0.5, 0.75)",
    'SetColor(q, "#1C1C1F")',
    "SetDynamicColor(q, 0.25, 0.5, 0.75)",
) + copy_styles(("a", "m"), ("s", "m"), ("s", "q"), ("p", "q")))

# The slider has no colour after copying a plain number. Check both
# a direct choice and what Copy Visual Style does after one XML read.
case("new-look", [
    "n = 2", "a = Slider(0, 5)", "b = Slider(0, 5)", "d = Slider(0, 5)",
    "p = 6", "q = 7", "r = 8", "t = 9", "e = Slider(0, 5)",
], copy_styles(("a", "n"), ("b", "n"), ("d", "n")) + [
    {"action": "reopen"},
] + copy_styles(("p", "a"), ("q", "e")) + run(
    'SetColor(b, "#1C1C1F")',
    "SetDynamicColor(b, 0.25, 0.5, 0.75)",
    "SetDynamicColor(d, 0.25, 0.5, 0.75)",
) + copy_styles(("r", "b"), ("t", "d")))

redefined = run("p = (1, 2)", "f(x) = x^2", "s = Slider(0, 3)", "u = BarChart({1, 2}, {2, 4}, 1)",
                "q = (3, 2)", "e = 3", "d = Slider(0, 3)")
numbers = [f"{name} = 4" for name in ("p", "f", "s", "u", "n")] + [
    "q = 30\u00b0", "w = 30\u00b0", "e = n + 1", "a = Slider(0, 5)", "b = Slider(0, 5)",
    "d = Slider(0, 5)"]
case("kept-look", numbers, [
    {"action": "reopen"}, template, *redefined,
    st("n", color=[10, 110, 60]), st("w", color=[110, 10, 60]), st("a", alpha=0.6),
    st("b", color=[10, 110, 60]),
])
case("kept-look", numbers, redefined)
# Copy Visual Style takes the numbers of a line as they are, and an inequality
# has an opacity of its own.
case("kept-look", triangles[:4] + [
    "t = Slider(0, 5)", "r = Slider(0, 5)", "f(x) = x^2 + 2", "area = Integral(f, 0, 2)",
    "bars = BarChart({1, 2}, {2, 4}, 1)", "k = Circle((9, 9), 1)", "o = Circle((9, 9), 2)",
    "g = Segment(A, B)", "h = Segment(A, C)", "l = Line(A, B)", "slope = Slope(l)",
    "i: x < -6", "j: y > 10", "m: x + y > 16"], [
    st("g", line=[15, 9], line_hidden=2, line_opacity=111),
    st("q", alpha=0.7),
    *copy_styles(("area", "t"), ("r", "bars"), ("k", "t"), ("h", "g"), ("i", "q"), ("j", "q"),
                 ("m", "q")),
    st("q", dynamic_color=["0.25", "0.5", "0.75", "0.4"]),
    *copy_styles(("o", "q"), ("slope", "q")),
])
# A polygon and its sides under changed default styles, and a locus and a curve
# taken out of the first view.
case("kept-look", ["T = (0, 0)"], changed + run(
    "A = (0, 0)", "B = (4, 0)", "C = (0, 4)", "q = Polygon(A, B, C)"))
case("kept-look", ["k = Circle((0, 0), 2)", "P = Point(k)", "Q = (x(P), 3)", "L = Locus(Q, P)",
                   "i: x^3 + y^3 = 1"],
     run("SetVisibleInView(L, 1, false)", "SetVisibleInView(i, 1, false)"))

# The bounds of input boxes and drop-down lists on ten backgrounds, of wrong
# inputs, and of boxes that cannot be selected.
BACKGROUNDS = [[255, 255, 255], [230, 255, 230], [255, 255, 0], [190, 190, 190], [128, 128, 128],
               [20, 20, 60], [0, 0, 0], [200, 30, 30], [0, 0, 255]]
boxes = [f"s{i}" for i in range(len(BACKGROUNDS) + 6)]
case("box-pixels", ["a = 5", "u = ?"] + [
    f"{name} = InputBox({'u' if 10 <= i < 13 else 'a'})" for i, name in enumerate(boxes)], [
    st(name, label_offset=[40 + 180 * (i % 3), 40 + 60 * (i // 3)], input_length=10,
       label_visible=False, symbolic=i == 12, color=[0, 0, 0])
    for i, name in enumerate(boxes)
] + [
    st(f"s{i + 1}", background=[*color, 255]) for i, color in enumerate(BACKGROUNDS)
] + [
    st("s10", temp_input=["3 +", "3+"]), st("s12", temp_input=["3 +", "3+"]),
    st("s11", temp_input=["3 +", "3+"], background=[0, 0, 255, 255], color=[0, 0, 200]),
    st("s13", selection_allowed=False), st("s14", selection_allowed=False, color=[28, 28, 31]),
])
lists = [f"L{i}" for i in range(len(BACKGROUNDS) + 2)]
case("box-pixels", [f"{name} = {{1, 2, 3}}" for name in lists], [
    st(name, label_offset=[40 + 180 * (i % 3), 40 + 60 * (i // 3)], label_visible=False,
       dropdown=0, color=[0, 0, 0])
    for i, name in enumerate(lists)
] + [
    st(f"L{i + 1}", background=[*color, 255]) for i, color in enumerate(BACKGROUNDS)
] + [st("L10", selection_allowed=False, color=[28, 28, 31])] + run(
    *(f"SetVisibleInView({name}, 1, true)" for name in lists)))
# Symbolic boxes of two sizes, at the lower and the upper edge, beyond them,
# and one with its text at the right.
case("box-pixels", ["a = 5", "m = {{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}"] + [
    f"s{i} = InputBox({'m' if i == 2 else 'a'})" for i in range(9)], [
    st("s0", label_offset=[20, 60], input_length=10),
    st("s1", label_offset=[220, 60], input_length=8, font=[True, 2, 0]),
    st("s2", label_offset=[20, 240], input_length=12),
    st("s3", label_offset=[20, 565], input_length=10),
    st("s4", label_offset=[220, 2], input_length=10),
    st("s5", label_offset=[420, 605], input_length=10),
    st("s6", label_offset=[220, 240], input_length=12, text_align="RIGHT"),
    st("s7", label_offset=[420, 240], input_length=9, font=[False, 0.5, 0]),
    st("s8", label_offset=[20, 420], input_length=20, font=[False, 1.4, 0]),
] + [st(f"s{i}", label_visible=False, symbolic=True) for i in range(9)])
# Boxes longer than the text area of the desktop program shows.
case("box-pixels", ["a = 5"] + [f"s{i} = InputBox(a)" for i in range(3)], [
    st(f"s{i}", label_offset=[x, 40 + 80 * i], input_length=length,
       label_visible=False, symbolic=i == 1)
    for i, (x, length) in enumerate(((-1500, 150), (-1400, 150), (40, 1)))])
# Documents that are saved, opened and saved again: texts with backslashes,
# quotes and line breaks, functions on an interval and points without a name.
topic("reopen")
twice = reopen + reopen
texts = ["n = 2", "A = (1, 2)", r't = "\frac{" + n + "}{3}"', r'u = Text("\alpha", A)',
         r'v = If(n > 1, "\alpha", "\beta")', r'L = {"\alpha", "\beta"}', r'm = Length("\alpha")',
         'b = "one\ntwo " + n', 'c = Length("one\ntwo")', 'q = "c" + UnicodeToLetter(34) + "d" + n',
         'd = Length("c" + UnicodeToLetter(34) + "d")', r'w = "\alpha"', 'o = "one\ntwo"']
case("reopen", texts, [])
case("reopen", texts, twice)
case("reopen", ["n = 2", r't = "a\\b" + n', r'm = Length("a\\b")', r'w = "a\\b"'], twice)
interval = ["k = 3", "f = Function(x^2, 0, k)", "g = Function(x^2, 0, 2)", "h = Function(t^2, t, 1, 3)",
            "p(x) = x^3", "q = Function(p, 0, k)", "r = Function(p, t, 0, 2)",
            "L = {Function(x^2, 0, 2), Function(sin(x), 1, k)}", "a = f(-1)", "b = g(5)", "c = f(2)",
            "d = q(4)", "u = h(0)", "v = r(3)"]
grown = [{"action": "set_number", "label": "k", "value": 5}]
case("reopen", interval, [])
case("reopen", interval, reopen)
case("reopen", interval, reopen + grown)
case("reopen", ["k = 3", "p(x) = x^3", "q = Function(p, k - 3, 4)",
                "l = Length(Function(p, -1, k), 0, 1)"], reopen)
# The other conics, with one point or none, and a move that gives the rest.
single = [pt("A", 0, 0), pt("B", 5, 1), "r = Segment(A, B)", "c: x^2 + y^2 = 4", "P = Intersect(r, c)",
          "s: x = 1", "p: y = x^2", "Q = Intersect(s, p)", "h: x^2 - y^2 = 1", "g: y = x + 1",
          "R = Intersect(g, h)", pt("D", 9, 0), "e = Circle(D, 1)", "S = Intersect(c, e)",
          "o = Semicircle((-2, 0), (2, 0))", "T = Intersect(s, o)",
          "U = Intersect(r, c, 1)", "V = Intersect(s, g)"]
case("reopen", single, [])
case("reopen", single, twice)
case("reopen", single, reopen + [mv("D", 2.5, 0), mv("A", -5, 0)])
# A slow plot is a slider, two corners of the view and a function.
slow = ["f(x) = sin(x)", "g = SlowPlot(f)", "h = SlowPlot(x^2, 0)"]
case("reopen", slow, twice)
case("reopen", slow, reopen + [{"action": "set_number", "label": "a", "value": 0.5}])
# A slow plot of a line without a name.
case("reopen", ["A = (0, 0)", "B = (2, 2)", "h = SlowPlot(Line(A, B), 0)", "v = h(-8)"], reopen)
# A command inside a command that makes a function of its own.
case("reopen", ["l = First(Function({0, 4, 1, 2, 3, 4, 5}), 2)", "n = Length(Function({0, 2, 1, 3, 5}))"],
     reopen)
# A point and a vector inside a command, and data functions of data functions.
case("reopen", ["v = Vector($vector(1, 2))", "M = Midpoint($point(1, 2), (3, 4))"], twice)
case("reopen", ["f = DataFunction({1, 2, 4, 7}, {3, 5, 1, 2})", "g = DataFunction({1, 2, 4, 7}, {3, 5, 1, 2}, 2 x)",
                "p(x) = x^2 + f(x)", "a = g(1)", "b = p(2)"], twice)
# The pieces of a line in a polygon: one, two, or none at first.
region = ["A = (0, 0)", "B = (6, 0)", "C = (6, 5)", "D = (0, 5)", "p = Polygon(A, B, C, D)",
          "E = (3, 1)", "q = Polygon(A, B, C, E, D)", "g: y = 2", "r = Segment((-1, 1), (8, 1))",
          "s = IntersectPath(g, p)", "t = IntersectPath(q, g)", "u = IntersectRegion(g, q)",
          "v = IntersectionPaths(p, r)", "k = IntersectPath(p, -3 x + 2 y = 1)"]
filled, notched = [mv("E", 3, 4)], [mv("E", 3, 1)]
case("reopen", region, [])
case("reopen", region, twice)
case("reopen", region, reopen + filled)
case("reopen", region, reopen + filled + notched)
case("reopen", region, filled + reopen)
case("reopen", region, filled + twice + notched)
region = [*region[:5], "E = (3, 4)", *region[6:]]
case("reopen", region, notched)
case("reopen", region, reopen + notched)
case("reopen", region, notched + twice)
case("reopen", region, notched + reopen + filled)
# Arguments with a variable of their own.
case("reopen", ["A = (0, 0)", "B = (4, 0)", "C = (0, 2)", "h = 2", "c = TriangleCurve(A, B, C, A^2 + h*B*C = C^2)",
                "d = TriangleCurve((1, 1), (2, 1/2), (3, 1/3), A + B = C)"],
     reopen + [{"action": "set_number", "label": "h", "value": 3}])
case("reopen", ["n = 50", "chart = BarChart(42, n, t^2, t, 4, 4)", "wide = BarChart(42, 50, t^2, t, 4, 4, 0.05)"],
     reopen + [{"action": "set_number", "label": "n", "value": 48}])
case("reopen", ["s = SolveODE(-y, 0, 1, 1, 0.01)", "r = SolveODE(-100*y, 0, 1, 1, 0.01)",
                "t = SolveODE(-y, x + y / 2, 1, 1, 3, 0.1)", "u = SolveODE(x / 5, x / 2, x, 0, 1, 1, 3, 0.1)"], twice)
case("reopen", ["A = (0, 0)", "a = Perimeter(ShortestDistance({Segment(A, (0, 1)), Segment(A, (2, 0))}, (2, 0), (0, 1), false))"],
     reopen + [mv("A", 1, 1)])
# An opened document is updated once more before the first move.
case("reopen", ["A = (0.5, 0.3)", "B = (3, 0)", "g = Circle(A, B)", "C = (-1.5, 0.4)", "D = (1.7, -0.2)",
                "h = Ellipse(C, D, 3)", "P = Intersect(g, h)"], reopen + [mv("A", -0.7, 2.4)])
case("reopen", ["A = (-3.7, 7.9)", "B = (0, -1)", "g = Parabola(A, Line(B, B + (1, 0.1)))", "C = (0.6, 1.6)",
                "D = (0.6, -0.4)", "h = Parabola(C, Line(D, D + (1, 0.1)))", "P = Intersect(g, h)"],
     reopen + [mv("A", 0, 1)])
case("reopen", ["s = SolveODE(0, -y, x, 0, 1, 1, 2, 0.1)"], twice)
# Roots counted in the view of the file. The start view is on screen when it is opened.
topic("rootsview")


def screen(*view):
    return {"action": "view", "view": view}


start, near, middle, wide, far = (215, 315, 50, 50), (-100, 315, 100, 50), (-80, 315, 80, 50), (320, 315, 30, 50), (-1600, 315, 80, 50)
run = lambda line: {"action": "run", "input": line}
roots = [run("P = Root(f)"), run("M = Midpoint(P_{1}, P_{2})")]
opened = [{"action": "reopen", "view": start}]
case("rootsview", ["f(x) = sin(x)"], [screen(*near), *roots])
case("rootsview", ["f(x) = sin(x)"], [screen(*near), *roots, *opened])
case("rootsview", ["f(x) = sin(x)"], [screen(*near), *roots, *opened, screen(*start)])
case("rootsview", ["f(x) = sin(x)"], [screen(*middle), *roots, *opened])
case("rootsview", ["f(x) = sin(x)"], [screen(*wide), *roots, *opened])
case("rootsview", ["f(x) = sin(x)"], [screen(*far), *roots, *opened])
case("rootsview", ["f(x) = sin(x)", "a = 1"], [screen(*near), *roots, *opened, {"action": "delete_and_undo", "label": "a"}])
case("rootsview", ["f(x) = sin(x)", "a = 1"],
     [screen(*near), *roots, *opened, screen(*start), {"action": "delete_and_undo", "label": "a"}])
case("rootsview", ["f(x) = sin(x)"], [screen(*near), run("E = Extremum(f)"), run("R = Roots(f, -4, 11)"), *opened])
case("rootsview", ["f(x) = sin(x)"], [screen(*far), run("L = {Root(f)}"), *opened])

# Numbers and angles that no drawing shows. A value without a definition is drawable
# (`GeoNumeric.isDrawable`), also an undefined one, and so is a copy of a drawable one.
topic("number-show")
unset = [run(f"SetValue({label}, {value})") for label, value in
         (("a", "?"), ("w", "?"), ("s", "?"), ("k", "infinity"), ("m", "2"))]
values = ["a = 1", "w = 30°", "s = Slider(0, 5)", "k = 2", "m = ?", "q = ?", "o = infinity", "d = 2 a"]
case("number-show", values, unset, infinite_values=True)
case("number-show", values, unset + reopen, infinite_values=True)
case("number-show", values, unset + twice, infinite_values=True)
copies = ["A = (1, 0)", "B = (0, 0)", "C = (0, 1)", "β = Angle(A, B, C)", "n = Slider(0, 5)", "p = 3", "g = 2 n", "δ = 2 β",
          "L = Sequence(Angle(A, B, (cos(i), sin(i))), i, 1, 3)", "M = {β, δ}", "N = {n, p, g}", "K = {30°, 40°}",
          "a = Element(L, 1)", "b = Element(M, 1)", "c = Element(M, 2)", "d = Element(N, 1)", "f = Element(N, 2)",
          "h = Element(N, 3)", "j = Element(K, 1)", "l = N(1)", "m = If(p > 2, β, δ)", "o = If(p > 2, n, p)",
          "q = If(p > 2, p, n)", "r = β", "s = n", "t = δ", "u = Element({n + 1, n}, 1)"]
case("number-show", copies, [])
case("number-show", copies, reopen)
case("number-show", copies, twice)
# The reader leaves the speed 1 out, and a definition without a track then has no animation
# (`GeoNumeric.needsAnimationAttributes`). Older files have the tag for every free number.


def saved_number(label, value, expression, animation, slider=""):
    definition = f'<expression label="{label}" exp="{expression}"/>' if expression else ""
    return (f'{definition}<element type="numeric" label="{label}"><value val="{value}"/>{slider}'
            '<show object="false" label="true"/><layer val="0"/><labelMode val="1"/>'
            f'{animation}</element>')


track = ('<slider min="-5" max="5" absoluteScreenLocation="true" width="200" x="30" y="50" fixed="false" '
         'horizontal="true" showAlgebra="true"/>')
read = [load_xml("".join(saved_number(*number) for number in (
    ("a", 4, "4", '<animation speed="1" type="0" playing="false"/>'),
    ("b", 0.5, "0.5", '<animation step="0.1" speed="1" type="0" playing="false"/>'),
    ("c", 3, "3", '<animation speed="2" type="0" playing="false"/>'),
    ("d", 7, "7", ""),
    ("e", 6, None, '<animation speed="1" type="0" playing="false"/>'),
    ("f", "NaN", None, '<animation step="1" speed="1" type="0" playing="false"/>'),
    ("g", 2, "2", '<animation speed="1" type="0" playing="false"/>', track),
    ("h", 1, "1 / 1", '<animation step="1" speed="1" type="0" playing="false"/>'),
)))]
case("number-show", [], read)
case("number-show", [], read + reopen)

out = Path(__file__).with_name("saved.json")
lines = ",\n".join("    " + json.dumps(c, separators=(", ", ": ")) for c in cases)
out.write_text('{\n  "cases": [\n' + lines + "\n  ]\n}\n")
print(f"{len(cases)} cases written to {out.name}")
