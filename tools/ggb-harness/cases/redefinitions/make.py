"""Writes inputs.json: the cases of Redefinitions.

A case makes the objects that a definition of `A` reads, `A` itself, an object
that reads `A`, and the objects that the new definition of `A` reads. Then it
types the new definition, takes it back, does it again, opens the saved file
and changes an input of the new definition.

`make.py` writes the committed cases: every pair of an old and a new
definition with one of the readers, the cases of others.py and moved.py, and all definitions
that read their own object. `make.py --all FILE` writes every combination.
Run `harness.sh redefinitions` (in the pinned container) afterwards.
"""

import json
import pathlib
import re
import sys

from moved import moved
from others import OTHERS

# Objects that definitions read, in the order in which they are made. Those of
# LATE stand after `A` and its reader when only the new definition reads them.
INPUTS = {
    "P": "P = (0, 0)",
    "Q": "Q = (2, 1)",
    "R": "R = (1, 3)",
    "k": "k = 3",
    "h": "h: y = 1",
    "w": "w: x^2 + y^2 = 4",
}
LATE = {
    "S": "S = (3, -1)",
    "T": "T = (1, 2)",
    "m": "m = 5",
    "n": "n = m - 1",
    "u": "u: y = x",
}

BEFORE = {
    "number": "A = 2",
    "numberd": "A = k + 1",
    "slider": "A = Slider(0, 5)",
    "angle": "A = 30°",
    "boolean": "A = true",
    "booleand": "A = k > 2",
    "point": "A = (1, 2)",
    "pointd": "A = P + (1, 1)",
    "midpoint": "A = Midpoint(P, Q)",
    "pathpoint": "A = Point(w)",
    "vector": "A = Vector(P, Q)",
    "line": "A: x + 2y = 4",
    "linec": "A = Line(P, Q)",
    "segment": "A = Segment(P, Q)",
    "circle": "A: x^2 + y^2 = 9",
    "circlec": "A = Circle(P, k)",
    "conic": "A: x^2 + 4y^2 = 16",
    "function": "A(x) = x^2 - 1",
    "functiond": "A(x) = k x",
    "text": 'A = "abc"',
    "textd": 'A = "v" + k',
    "list": "A = {1, 2, 3}",
    "listd": "A = {k, 2}",
    "implicit": "A: x^3 + y^3 = 9",
    "parametric": "A: X = P + t (1, 2)",
}

AFTER = {
    "number": "A = 4",
    "copy": "A = m",
    "sum": "A = m + 1",
    "chain": "A = n + 1",
    "angle": "A = 45°",
    "boolean": "A = false",
    "compare": "A = m > 2",
    "point": "A = (2, 3)",
    "pointcopy": "A = S",
    "pointsum": "A = S + (1, 1)",
    "midpoint": "A = Midpoint(S, P)",
    "pathpoint": "A = Point(u)",
    "crossing": "A = Intersect(u, h)",
    "vector": "A = Vector(P, S)",
    "line": "A: y = m x + 1",
    "linec": "A = Line(P, S)",
    "segment": "A = Segment(P, S)",
    "circle": "A: x^2 + y^2 = 25",
    "circlec": "A = Circle(P, S)",
    "conic": "A: x^2 + m y^2 = 20",
    "function": "A(x) = 2x + 1",
    "functiond": "A(x) = m x - 2",
    "text": 'A = "xyz"',
    "textd": 'A = "v" + m',
    "list": "A = {4, 5}",
    "listd": "A = {m, 1}",
    "implicit": "A: x^3 + m y^3 = 9",
    "parametric": "A: X = S + t (1, 2)",
    "parametricconic": "A: X = S + (2 cos(t), 2 sin(t))",
    "polygon": "A = Polygon(P, S, T)",
}

NUMBER = ["r = A + 1", "r = (A, 1)", "r = Circle(P, A)", "r(x) = A x", "r: y = A x + 1", "r = If(A > 1, 1, 2)"]
BOOLEAN = ["r = !A", "r = If(A, 1, 2)"]
POINT = ["r = A + (1, 1)", "r = x(A)", "r = Segment(A, Q)", "r = Midpoint(A, Q)", "r = Circle(A, 2)", "r = Vector(A)"]
VECTOR = ["r = 2A", "r = Length(A)", "r = Translate(Q, A)"]
LINE = ["r = Intersect(A, h)", "r = PerpendicularLine(P, A)", "r = Distance(R, A)", "r = Point(A)", "r = Slope(A)",
        "r = Reflect(R, A)"]
CONIC = ["r = Intersect(A, h)", "r = Center(A)", "r = Point(A)", "r = Radius(A)", "r = Tangent(R, A)", "r = Distance(R, A)"]
FUNCTION = ["r = A(2)", "r(x) = A(x) + 1", "r = Derivative(A)", "r = Root(A)", "r = Intersect(A, h)", "r = Integral(A, 0, 1)"]
TEXT = ['r = A + "z"', "r = Length(A)"]
LIST = ["r = Sum(A)", "r = Element(A, 1)", "r = Length(A)", "r = 2A", "r = Reverse(A)"]
IMPLICIT = ["r = Intersect(A, h)", "r = Point(A)"]
ANY = ["", 'r = "t" + A', "r = {A}"]

READERS = {
    "number": NUMBER, "slider": NUMBER, "angle": NUMBER, "boolean": BOOLEAN, "midpoint": POINT, "point": POINT,
    "pathpoint": POINT, "vector": VECTOR, "line": LINE, "parametric": LINE, "segment": LINE, "circle": CONIC,
    "conic": CONIC, "function": FUNCTION, "text": TEXT, "list": LIST, "implicit": IMPLICIT,
}


def readers(before):
    kind = before if before in READERS else before[:-1]
    return READERS[kind] + ANY


def needed(lines):
    """The inputs that `lines` read, with those that they read."""
    found, text = set(), " ".join(lines)
    while True:
        names = {name for name in re.findall(r"[A-Za-z]+", text) if name in INPUTS | LATE} - found
        if not names:
            return found
        found |= names
        text = " ".join((INPUTS | LATE)[name].split("=", 1)[1] for name in names)


def steps(new, inputs):
    out = [["type", new], ["undo"], ["redo"], ["reopen"]]
    for name in ("m", "k"):
        if name in inputs:
            out.append(["number", name, 1])
    for name, at in (("S", (1, 4)), ("P", (-1, 1))):
        if name in inputs:
            out.append(["point", name, *at])
    return out


def replaced(before, after, reader, early):
    """`A` made as `before` and defined again as `after` while `reader` reads it."""
    old, new = BEFORE[before], AFTER[after]
    first = needed([old, reader])
    late = needed([new]) - first
    lines = [line for name, line in INPUTS.items() if name in first | late]
    rest = [line for name, line in LATE.items() if name in late]
    script = lines + rest + [old] if early else lines + [old]
    script += [reader] if reader else []
    script += [] if early else rest
    name = re.sub(r"[^A-Za-z0-9]+", "", reader.replace("+", "plus").replace("{", "list").replace("!", "not")) or "none"
    return {
        "id": f"{before}-{after}-{name}-{'early' if early else 'late'}",
        "script": script,
        "steps": steps(new, needed([new])),
    }


# A definition that reads the object itself.
ITSELF = {
    "number": ["A = 5", ["A = A", "A = A + 1", "A = A - 3", "A = 2A", "A = A^2", "A = -A", "A = If(A > 1, 0, 1)",
                         "A = Max(A, 9)", "A = {A}", "A = (A, 1)", 'A = "v" + A', "A = A > 1", "A(x) = A x",
                         "A = Circle(P, A)", "A = A + k", "A = A°", "A = k", "A = r", "A = r + 1", "A = x(P) + A"]],
    "slider": ["A = Slider(0, 5)", ["A = A", "A = A + 1", "A = A + 9", "A = A - 9"]],
    "numberd": ["A = k + 1", ["A = A", "A = A + 1", "A = k + 1", "A = 7"]],
    "angle": ["A = 30°", ["A = A", "A = 2A", "A = A + 10°", "A = A + 1"]],
    "boolean": ["A = true", ["A = A", "A = !A", "A = A && k > 9", "A = If(A, 1, 2)"]],
    "booleand": ["A = k > 2", ["A = A", "A = !A"]],
    "point": ["A = (1, 2)", ["A = A", "A = A + (1, 1)", "A = 2A", "A = -A", "A = (x(A), 5)", "A = (y(A), x(A))",
                             "A = Midpoint(A, Q)", "A = Rotate(A, 90°)", "A = Translate(A, Vector(P, Q))", "A = x(A)",
                             "A = Reflect(A, P)", "A = {A}", "A = Segment(A, Q)", "A = Circle(A, 1)",
                             "A = Vector(A)", "A = r", "A = (A + Q) / 2"]],
    "pointd": ["A = P + (1, 1)", ["A = A", "A = A + (1, 1)"]],
    "pathpoint": ["A = Point(w)", ["A = A", "A = A + (1, 1)", "A = Midpoint(A, P)", "A = 2A"]],
    "vector": ["A = Vector((1, 2))", ["A = A", "A = 2A", "A = -A"]],
    "line": ["A: x + 2y = 4", ["A = A", "A: A", "A = PerpendicularLine(P, A)", "A = Translate(A, Vector(P, Q))",
                               "A = Rotate(A, 90°)", "A = Reflect(A, P)", "A = 2A"]],
    "circle": ["A: x^2 + y^2 = 9", ["A = A", "A = Translate(A, Vector(P, Q))", "A = Dilate(A, 2)",
                                    "A = Center(A)", "A = Rotate(A, 90°, Q)", "A = Radius(A)"]],
    "function": ["A(x) = x^2 - 1", ["A(x) = A(x)", "A = A", "A(x) = A(x) + 1", "A = A + 1", "A = 2A", "A = A(2)",
                                    "A(x) = A(x + 1)", "A = Derivative(A)", "A(x) = A(2) x", "A(x) = A(A(x))",
                                    "A = Integral(A)"]],
    "functiond": ["A(x) = k x", ["A(x) = A(x)", "A(x) = A(x) + 1"]],
    "text": ['A = "abc"', ["A = A", 'A = A + "z"', "A = Length(A)", 'A = A + k']],
    "textd": ['A = "v" + k', ["A = A", 'A = A + "z"']],
    "list": ["A = {1, 2, 3}", ["A = A", "A = Append(A, 4)", "A = 2A", "A = Reverse(A)", "A = Sum(A)", "A = {A}",
                               "A = Join(A, {k})", "A = Element(A, 1)", "A = A(1)"]],
    "listd": ["A = {k, 2}", ["A = A", "A = Append(A, 4)"]],
    "implicit": ["A: x^3 + y^3 = 9", ["A = A", "A = Translate(A, Vector(P, Q))"]],
}


def itself():
    for kind, (old, lines) in ITSELF.items():
        base = kind if kind in READERS else kind[:-1]
        for at, new in enumerate(lines, 1):
            for reader in dict.fromkeys(["", READERS[base][0]]):
                if re.search(r"= r\b", new) and not reader:
                    continue
                read = needed([old, reader, new])
                script = [line for name, line in INPUTS.items() if name in read]
                script += [old] + ([reader] if reader else [])
                more = [["number", "k", 1]] if "k" in read else []
                yield {
                    "id": f"itself-{kind}-{at:02}-{'read' if reader else 'alone'}",
                    "script": script,
                    "steps": [["type", new], ["undo"], ["redo"], ["type", new], ["reopen"], ["type", new]] + more,
                }
                yield {
                    "id": f"itself-{kind}-{at:02}-{'read' if reader else 'alone'}-edit",
                    "script": script,
                    "steps": [["edit", "A", re.split("[=:]", new, maxsplit=1)[1].strip()], ["undo"], ["redo"]] + more,
                }


def others():
    for name, script, new in [*OTHERS, *moved()]:
        yield {
            "id": f"other-{name}",
            "script": script,
            "steps": [["type", step] if isinstance(step, str) else step for step in new],
        }


def pair(before, after):
    """The cases of one old and one new definition."""
    for reader in readers(before):
        yield replaced(before, after, reader, False)
        if needed([AFTER[after]]) & set(LATE):
            yield replaced(before, after, reader, True)


def everything():
    for before in BEFORE:
        for after in AFTER:
            yield from pair(before, after)
    yield from others()
    yield from itself()


def committed():
    """One case of every pair, with another reader each time."""
    for row, before in enumerate(BEFORE):
        for column, after in enumerate(AFTER):
            cases = list(pair(before, after))
            yield cases[(5 * row + 7 * column) % len(cases)]
    yield from others()
    yield from itself()


def main():
    if sys.argv[1:2] == ["--all"]:
        target = pathlib.Path(sys.argv[2])
        cases = list(everything())
    else:
        target = pathlib.Path(__file__).with_name("inputs.json")
        cases = list(committed())
    assert len({case["id"] for case in cases}) == len(cases)
    target.write_text("[\n" + ",\n".join(json.dumps(case, ensure_ascii=False) for case in cases) + "\n]\n")
    print(len(cases), "cases")


if __name__ == "__main__":
    main()
