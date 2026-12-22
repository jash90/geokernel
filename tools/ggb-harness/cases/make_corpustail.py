"""Record a repeated Shuffle and a tangent on a hyperbola near its open end."""

from caselib import Cases

cases = Cases("corpustail")
cases.case("shuffle", ["n = 8", "pool = {1, 3, 5, n}", "b = Button()"], [
    {"action": "run", "line": "SetSeed(7)"},
    {"action": "run", "line": "order = Shuffle(pool)"},
    {
        "action": "set_script",
        "label": "b",
        "event": "click",
        "text": "order = Shuffle(pool)",
    },
    {"action": "click", "label": "b"},
    {"action": "run", "line": "SetValue(n, 6)"},
    {"action": "run", "line": "check = RandomBetween(1, 1000)"},
])
cases.case("hyperbolatangent", [
    "A = (0, 0)",
    "B = (6, 2)",
    "h = Hyperbola(A, B, 1)",
    "P = Point(h, 0.00036)",
    "g = Tangent(P, h)",
    "Q = (2, 1)",
    "R = Reflect(Q, g)",
], [])
cases.write()
