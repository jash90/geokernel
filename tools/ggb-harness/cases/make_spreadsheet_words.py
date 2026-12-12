#!/usr/bin/env python3
"""Words typed into cells without an equals sign (RelativeCopy.prepareNewValue
with the function variables of the input bar)."""

import json
from pathlib import Path


def edit(cell, source):
    return {"action": "edit", "cell": cell, "input": source}


def command(source, *labels):
    return {"action": "command", "input": source, "observe": list(labels)}


def observe(*labels):
    return command("zz = 0", *labels)


def case(topic, *actions):
    return {
        "id": f"spreadsheet-typedwords-{topic}",
        "group": "spreadsheet",
        "script": [],
        "steps": [{"action": "initial"}],
        "spreadsheet": list(actions),
    }


WORDS = ["t", "text", "tt", "xt", "ty", "te", "z", "xyz", "ex", "pi", "tan", "xx", "yy", "et"]
PROBE = ["π", "2pi", "pi+1", "e", "2e", "ℯ", "x*x", "x x", "x^2+y", "sin(x)", "x+1", "2x", "x y", "x*y", "sqrt(2)", "exp(1)", "sinx", "x2", "2x+e", "i", "2pi x", "e x", "e^x", "y^2", "1+e", "x+pi"]
CELLS = [f"A{row}" for row in range(1, len(WORDS) + 1)]

cases = [
    *(case(f"{101 + i}", edit("A1", word), observe("A1")) for i, word in enumerate(WORDS + PROBE)),
    case("002", edit("A1", "t^2"), edit("A2", "2t+1"), edit("A3", "sin(t)"), edit("A4", "x+t"),
         edit("A5", "y+1"), edit("A6", "x+y"), observe("A1", "A2", "A3", "A4", "A5", "A6")),
    case("003", command("a = 2"), edit("A1", "a t"), edit("A2", "t a"), edit("A3", "t"),
         command("t = 5", "A1", "A2", "A3")),
    case("005", edit("A1", "sqrt(2)"), observe("A1")),
    case("006", edit("A1", "x+1"), observe("A1")),
    case("007", edit("A1", "x^2"), edit("A2", "x+1"), edit("A3", "1+2"), observe("A1", "A2", "A3")),
    case("008", edit("A1", "word"), edit("A2", "1+2"), edit("A3", "x^2"), observe("A1", "A2", "A3")),
    case("009", edit("A1", "pi"), observe("A1")),
    case("010", edit("A1", "t"), observe("A1")),
]

Path(__file__).with_name("spreadsheet_words.json").write_text(
    json.dumps({"cases": cases}, indent=2) + "\n", encoding="utf-8"
)
