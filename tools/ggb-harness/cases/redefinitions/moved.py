"""New definitions after the objects that they read were moved, commands that get an output back, and
parametric forms without a label of their own."""

BACK = [["undo"], ["redo"], ["reopen"]]
# the recorder moves without a step, which the undo of the next one would take back
STEP = "Z = (9, 9)"
READ = ["a = 2", "r = a + 1"]
CROSSING = ["w: x^2 + y^2 = 4", "h: y = 1", "F = Intersect(w, h)"]
CIRCLE = "w: x^2 + y^2 = 4"

MOVED = [
    ("moved-number", ["k = 3", *READ, "m = 5"],
     [["number", "m", 7], "m = 6", "a = (m, k)", *BACK, ["number", "m", 2]]),
    ("moved-number-once", ["k = 3", *READ, "m = 5"],
     [["number", "m", 7], STEP, "a = (m, k)", *BACK, ["number", "m", 2]]),
    ("moved-slider", [*READ, "m = Slider(0, 10)"],
     [["number", "m", 7], "m = 6", "a = (m, 1)", *BACK, ["number", "m", 2]]),
    ("moved-boolean", [*READ, "t1 = true"],
     [["boolean", "t1", False], "t1 = true", "a = If(t1, 5, 6)", *BACK, ["boolean", "t1", False]]),
    ("moved-cell", [*READ, "C1 = 5"],
     [["number", "C1", 7], "C1 = 6", "a = C1 + 1", *BACK, ["number", "C1", 2]]),
    ("moved-point", ["A = (0, 0)", "c = Circle(A, 2)", "r = Radius(c)", "B = (3, 0)"],
     [["point", "B", 4, 0], "B = (5, 0)", "c = Circle(A, B)", *BACK, ["point", "B", 1, 1]]),
    ("moved-point-dependent", ["A = (0, 0)", "c = Circle(A, 2)", "r = Radius(c)", "B = (3, 0)"],
     [["point", "B", 4, 0], "B = A + (1, 1)", "c = Circle(A, B)", *BACK, ["point", "A", 1, 0]]),
    ("moved-dependent", ["k = 3", *READ, "m = 5"],
     [["number", "m", 7], "m = k + 1", "a = (m, k)", *BACK, ["number", "k", 1]]),
    ("moved-output", [*CROSSING, "e = F_1 + (1, 1)", "s = F_2 + (1, 1)", "m = 5"],
     [["number", "m", 7], "m = 6", "F_1 = (m, 1)", *BACK]),
    ("moved-crossing", [*READ, "m = 5"],
     [["number", "m", 1], CIRCLE, "h: y = m", "F = Intersect(w, h)", "a = F_1", *BACK, ["number", "m", 0]]),
    ("moved-crossing-output", [*CROSSING, "e = F_1 + (1, 1)", "s = F_2 + (1, 1)", "m = 5"],
     [["number", "m", 1], "k: y = m", "G = Intersect(w, k)", "F_1 = G_1 + (0, m)", *BACK]),
    ("moved-crossing-before", ["m = 5", *CROSSING, "e = F_1 + (1, 1)", "s = F_2 + (1, 1)"],
     [["number", "m", 1], "k: y = m", "G = Intersect(w, k)", "F_1 = G_1 + (0, m)", *BACK]),
    ("moved-crossing-early", ["m = 5", *READ],
     [["number", "m", 1], CIRCLE, "h: y = m", "F = Intersect(w, h)", "a = F_1", *BACK, ["number", "m", 0]]),
    ("moved-crossing-new", ["m = 5", CIRCLE, "h: y = m", "a = (1, 2)", "r = x(a)"],
     [["number", "m", 1], STEP, "a = Intersect(w, h)", *BACK, ["number", "m", 0]]),
    ("moved-crossing-later", ["a = (1, 2)", "r = x(a)", "m = 5", CIRCLE, "h: y = m"],
     [["number", "m", 1], STEP, "a = Intersect(w, h)", *BACK, ["number", "m", 0]]),
    ("crossing-sum", [CIRCLE, "h: y = 1", *READ], ["a = Intersect(w, h)", *BACK]),
    ("crossing-list", [CIRCLE, "h: y = 1", "a = 2", "r = {a}"], ["a = Intersect(w, h)", *BACK]),
    ("moved-path", ["m = 1", *READ],
     [["number", "m", 4], "s = Segment((0, 0), (m, 0))", "D = Point(s)", ["point", "D", 3, 0], STEP, "a = x(D)", *BACK,
      ["number", "m", 6]]),
    ("moved-path-later", [*READ, "m = 1", "s = Segment((0, 0), (m, 0))", "D = Point(s)"],
     [["point", "D", 0.5, 0], ["number", "m", 4], ["point", "D", 3, 0], STEP, "a = x(D)", *BACK, ["number", "m", 6]]),
    ("moved-read-once", [*READ, "m = a + 3"],
     ["m = 5", ["number", "m", 7], "m = 6", "a = m + 1", *BACK, ["number", "m", 2]]),
    ("moved-read-once-then", [*READ, "m = a + 3"],
     ["m = 5", ["number", "m", 7], STEP, "a = m + 1", *BACK, ["number", "m", 2]]),
    ("moved-line", ["P = (1, 3)", "Z = (0, 0)", "A = Midpoint(P, Z)", "r = A + (1, 1)", "g: y = x + 1"],
     ["g: y = 2 x", "A = Reflect(P, g)", *BACK]),
    ("back-crossing", [*CROSSING, "e = F_1 + (1, 1)"], ["w: y = x", CIRCLE, *BACK]),
    ("back-crossing-alone", CROSSING, ["w: y = x", CIRCLE, *BACK]),
    ("back-crossing-second", [*CROSSING, "s = F_2 + (1, 1)", "q = 4"], ["w: y = x", CIRCLE, *BACK]),
    ("back-crossing-circle", [*CROSSING, "e = F_1 + (1, 1)", "B = (2, 0)"],
     ["w: y = x", "w = Circle((0, 0), B)", *BACK]),
    ("back-crossing-moved", [*CROSSING, "s = F_2 + (1, 1)"],
     ["w: y = x", ["point", "F_2", 3, 3], STEP, CIRCLE, *BACK]),
    ("back-crossing-typed", [*CROSSING, "s = F_2 + (1, 1)"], ["w: y = x", "F_2 = (5, 5)", CIRCLE, *BACK]),
    ("back-crossing-dependent", [*CROSSING, "s = F_2 + (1, 1)"],
     ["w: y = x", "F_2 = F_1 + (5, 5)", CIRCLE, *BACK]),
    ("back-crossing-number", [*CROSSING, "e = F_1 + (1, 1)"], ["w: y = x", "F_2 = 7", CIRCLE, *BACK]),
    ("back-crossing-cubic", ["g: x^3 - 4 x - y = 0", "h: y = 1", "F = Intersect(g, h)", "e = F_1 + (1, 1)"],
     ["g: y = x", "g: x^3 - 4 x - y = 0", *BACK]),
    ("back-crossing-cubic-circle", ["g: x^3 - 4 x - y = 0", "h: y = 1", "F = Intersect(g, h)", "e = F_1 + (1, 1)"],
     ["g: x^2 + y^2 = 4", "g: x^3 - 4 x - y = 0", *BACK]),
    ("tangent-line", ["w: y = x", "B = (5, 1)", "g = Tangent(B, w)"], [CIRCLE, *BACK]),
    ("back-tangent", [CIRCLE, "B = (5, 1)", "g = Tangent(B, w)", "e = Slope(g_1)"], ["w: y = x", CIRCLE, *BACK]),
    ("back-tangent-alone", [CIRCLE, "B = (5, 1)", "g = Tangent(B, w)"], ["w: y = x", CIRCLE, *BACK]),
]

FORMS = [
    ("line", "X = P + t v"), ("line-pair", "X = (t, 2 t)"), ("line-named", "g = (t, 2 t + 1)"),
    ("line-other", "X = (u, 2 u + 1)"), ("line-sum", "g = P + t v"),
    ("parabola", "X = (t^2, 2 t)"), ("parabola-named", "g = (t^2, 2 t)"), ("parabola-sum", "g = P + (t^2, 2 t)"),
    ("ellipse", "X = (2 cos(t), 3 sin(t))"), ("ellipse-named", "g = (2 cos(t), 3 sin(t))"),
    ("ellipse-sum", "X = P + (2 cos(t), 3 sin(t))"),
    ("curve", "X = (t, t^3)"), ("curve-named", "g = (t, t^3)"), ("curve-sum", "X = P + (t^3, t)"),
    ("curve-sum-named", "g = P + (t^3, t)"), ("curve-other", "X = (u, u^3)"),
]


def moved():
    yield from MOVED
    for name, line in FORMS:
        yield (f"form-{name}", ["P = (1, 1)", "v = Vector((1, 2))"], [line, *BACK, ["point", "P", 2, 0]])
        if line.startswith("g"):
            yield (f"form-{name}-read", ["P = (1, 1)", "v = Vector((1, 2))", "g = 2", "r = {g}"], [line, *BACK])
