#!/usr/bin/env python3
"""A text that `=t` left in a cell while the tangent `t` was undefined: the
tangents get the same names as without it, also when the cell loses it. A cell
with the name that a tangent gets later stays a text."""

import json
from pathlib import Path


def edit(cell, source):
    return {"action": "edit", "cell": cell, "input": source}


def command(source, *labels):
    return {"action": "command", "input": source, "observe": list(labels)}


def sheet(topic, *actions):
    return {
        "id": f"spreadsheet-textname-{topic}",
        "group": "spreadsheet",
        "script": [],
        "steps": [{"action": "initial"}],
        "spreadsheet": list(actions),
    }


def case(topic, *actions):
    return sheet(
        topic,
        command("A = (0, 0)"),
        command("P = (0.5, 0)"),
        command("c = Circle(A, 1)"),
        command("t = Tangent(P, c)"),
        edit("D1", "=t"),
        command("SetCoords(P, 2, 0)", "t", "t_{1}"),
        command("p = PerpendicularLine(A, t)", "p"),
        command("q = Slope(t)", "q"),
        *actions,
        command("zz = 1", "t", "t_{1}", "p", "q"),
        {"action": "reload"},
        command("zy = 1", "t", "t_{1}", "p", "q"),
    )


def later(topic, create, source, change):
    return sheet(
        topic,
        command("A = (0, 0)"),
        command("B = (3.5, 0)"),
        command("P = (0.5, 0)"),
        command("c = Circle(A, 3)"),
        command("d = Circle(B, 1)"),
        command(create),
        edit("E4", source),
        command(change),
        {"action": "copy", "cell": "J1", "target": "J1"},
        edit("H1", "1"),
        edit("H2", "2"),
        {"action": "undo"},
        {"action": "redo"},
        {"action": "reload"},
        edit("H3", "3"),
    )


cases = [
    case("001", command('Rename(D1, "u")')),
    case("002", edit("D1", "7")),
    later("003", "t = Tangent(P, c)", "=Slope(t_{1})", "c = Circle(A, 0.2)"),
    later("004", "t = Tangent(P, c)", "=t_{1}", "c = Circle(A, 0.2)"),
    later("005", "t = Tangent(c, d)", "=Slope(t_{3})", "c = Circle(A, 2)"),
    later("006", "t = Line(A, A)", "=t", "t = Line(A, B)"),
    later("007", "t = Line(A, B)", "=t", "SetCoords(B, 3, 2)"),
    later("008", "t = Ray(A, A)", "=t", "t = Ray(A, B)"),
    later("009", "t = Segment(A, B)", "=t", "SetCoords(B, 3, 2)"),
    later("010", "t = Tangent(P, c)", "=t", "SetCoords(P, 4, 2)"),
]

Path(__file__).with_name("spreadsheet_textname.json").write_text(
    json.dumps({"cases": cases}, indent=2) + "\n", encoding="utf-8"
)
