"""Supplementary t-pairs: equations typed without a label.

`GeoElement.getDefaultLabel` names an equation by its form: `y = <rhs>` with
no `y` on the right takes the next function letter (`f`, `g`, `h`, `p`, ...),
any other equation `eq1`, `eq2`, .... `Parser.command` decides before that
whether the left side of the `=` is a name (`xy = 1` is a number `xy`) or a
side of an equation (`x y = 1` is a hyperbola). A comparison (`y <= x^2`,
`x == 5`) is no equation and takes a lower-case letter.

Writes golden/t-pairs/unlabelledequations-scripts.jsonl; record it with
`GGB_TPAIRS_SCRIPTS=unlabelledequations-scripts.jsonl
GGB_TPAIRS_OUT=unlabelledequations.jsonl tools/ggb-harness/harness.sh tpairs`.
"""

import json
import pathlib

FILE = ("source/shared/common-jre/src/test/java/org/geogebra/common/kernel/"
        "geokernel/UnlabelledEquationsTest.java")

# Every input of these groups runs in a construction of its own.
SINGLE = {
    "explicit": [
        "y = x^2", "y=x^2", "y = x²", "y = 2x + 1", "y = 3", "y = x",
        "y = sin(x)", "y = x^3", "y = 1/x", "y = sqrt(x)", "y = abs(x)",
        "(y) = x^3", "y = If(x < 1, x, 2)", "y = If(x > 0, x^2)",
    ],
    "implicit": [
        "y = y^2", "y = x y", "x = 5", "x=5", "x = y", "x = y^2",
        "x = sin(y)", "x^2 + y^2 = 9", "x² + y² = 9", "x² = 4", "y² = x",
        "x²y = 1", "2x + 3y = 6", "-x + y = 2", "3 = x", "5 = y", "x y = 1",
        "x^3 + y^3 = 1", "x^2/9 + y^2/4 = 1", "(x - 1)^2 + (y - 2)^2 = 4",
        "(x - 1) (y + 2) = 3", "|x| + |y| = 1", "sin(x) = y",
        "sin(x) = cos(y)", "sqrt(x) = y", "x(y) = 1", "y(x) = x^2",
        "x = x", "2 = 3", "1 = 1",
    ],
    "constants": [
        "pi = 3", "Pi = 3", "π = 3", "true = false", "true = x", "inf = 3",
        "euler_gamma = 1", "deg = 3", "rad = 3", "ℯ = 3",
    ],
    "names": ["xy = 1", "xy = x", "r = 2", "f(x) = x^2", "X = (1, 2)"],
    "comparisons": [
        "y <= x^2", "y >= x", "x <= 3", "2 <= x", "x^2 + y^2 <= 4",
        "y < x^2", "x > 3", "x == 5", "1 == 1", "2 != 3",
    ],
    "coordinateValues": [
        "x = (1, 2)", "y = (1, 2)", "x = {1, 2}", "y = {1, 2}", "x = 1..3",
        "z = 3", "x = 2 y = 3",
    ],
    "families": [
        "x^2 + y^2 = {1, 4}", "y = {x, 2x}", "y = {x, x^2}", "x + y = {1, 2}",
        "y = x + {1, 2}", "x = {y, 2}", "{1, 2} = x", "y = {1, 2} x",
        "x = Derivative(x^3)", "y = Derivative(x^2)",
        "y = Sequence(k x, k, 1, 3)", "x = Sequence(k, k, 1, 3)",
    ],
    "errors": [
        "y = undefinedname", "a - b = 3", "f(x) = y",
        "y = x^2 + 2x + 1, x > 0", "y =", "= x", "x^2 + = 3",
    ],
}

# The inputs of these groups share one construction.
SEQUENCES = {
    "order": [
        "y = x^2", "y = 2x + 1", "y = x^3", "x^2 + y^2 = 9", "x = 5",
        "y = sin(x)", "2x + 3y = 6", "y = 4", "y = 5", "y = 6", "y = 7",
        "y = 8",
    ],
    "taken": [
        "f = 3", "g(x) = x", "y = x^2", "eq1 = 2", "x = 5",
        "c: x^2 + y^2 = 1", "x^2 + y^2 = 4",
    ],
    "objects": [
        "a = 2", "A = (1, 3)", "y = a x + 1", "a x + y = 3", "x(A) + y = 2",
        "x(A) = x", "a^2 = 4", "a - 2 = x", "x = a", "y = x(A)", "y = a",
        "a + 1 = 3", "a <= 3",
    ],
    "functions": [
        "h(x) = x^2", "y = h(x)", "h(2) = x", "y = h(2)", "y = h(x - 1) + 2",
    ],
    "commands": [
        "A = (0, 0)", "B = (4, 0)", "y = Distance(A, B)",
        "y = Distance(A, B) x^2", "y = Derivative(x^3)",
        "x = Length({1, 2})",
    ],
    "beside": [
        "A = (0, 0)", "B = (4, 1)", "Line(A, B)", "y = 2", "Circle(A, B)",
        "x^2 + y^2 = 4", "y = x^2",
    ],
    # a coordinate next to a value that is no number is dropped
    "values": [
        "A = (1, 2)", "B = (3, 5)", "v = (2, 1)", "x = A", "y = A + (1, 1)",
        "x = Midpoint(A, B)", "y = v", "x = 2v", "y = true", "x = \"text\"",
        "y = {A, B}", "x = {x, 2}", "y = Line(A, B)", "x = Circle(A, B)",
        "y = Segment(A, B)", "x = x(A)", "y = (y, 2)",
    ],
    "read": ["y = x^2", "f(2)", "x = 5", "Intersect(f, eq1)"],
}


def main():
    out = pathlib.Path(__file__).resolve().parents[3] / "golden" / "t-pairs"
    tests = [(f"{group}{number}", [source])
             for group, sources in SINGLE.items()
             for number, source in enumerate(sources, 1)]
    tests += SEQUENCES.items()
    lines = []
    line = 1
    for test, inputs in tests:
        steps = []
        for source in inputs:
            steps.append({"line": line, "call": "add", "input": source})
            line += 1
        lines.append(json.dumps({"file": FILE, "test": test, "complete": True,
                                 "steps": steps}, ensure_ascii=False))
    (out / "unlabelledequations-scripts.jsonl").write_text(
        "\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
