#!/usr/bin/env python3
"""FillCells that replaces an occupied cell with a command of several
outputs (CmdFillCells, removePossibleGeo, RelativeCopy)."""

import json
from pathlib import Path


def command(source, *labels):
    return {"action": "command", "input": source, "observe": list(labels)}


def case(topic, number, *actions):
    return {
        "id": f"spreadsheet-{topic}-{number:03}",
        "group": "spreadsheet",
        "script": [],
        "steps": [{"action": "initial"}],
        "spreadsheet": list(actions),
    }


SETUP = ("O = (0, 0)", "g: y = 0", "c = Circle(O, 2)")

cases = [
    case("fillmulti", 1, *(command(line) for line in SETUP),
         command("B1 = 7", "B1"), command("q = B1 + 1"),
         command("FillCells(B1:B1, Intersect(g, c))", "B1", "C1"),
         command("ok = IsDefined(Object(\"q\"))", "ok")),
]

Path(__file__).with_name("spreadsheet_fillmulti.json").write_text(
    json.dumps({"cases": cases}, indent=2) + "\n", encoding="utf-8"
)
