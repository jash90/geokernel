#!/usr/bin/env python3
"""Fill commands with a label, FillCells over cells that others read and
fills that change the kind of a cell a formula reads (CmdFillRow,
CmdFillColumn, CmdFillCells)."""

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


cases = [
    case("filllabel", 1, command("r = FillRow(1, {7, 8})", "A1", "B1"),
         command("ok = IsDefined(Object(\"r\"))", "ok", "A1", "B1")),
    case("filllabel", 2, command("r = 5", "r"), command("r = FillRow(2, {7, 8})", "r"),
         command("ok = IsDefined(Object(\"A2\"))", "r", "ok")),
    case("filllabel", 3, command("s = FillColumn(1, {7, 8})", "A1", "A2"),
         command("ok = IsDefined(Object(\"s\"))", "ok", "A1", "A2")),
    case("filllabel", 4, command("s = FillCells(A1:B1, 3)", "A1", "B1"),
         command("ok = IsDefined(Object(\"s\"))", "ok", "A1", "B1")),
    case("filllabel", 5, command("s = 5", "s"), command("s = FillCells(A1:B1, 3)", "s"),
         command("ok = IsDefined(Object(\"A1\"))", "ok")),
    case("filllabel", 6, command("s = 5", "s"), command("s = FillColumn(1, {A3, 8})", "s"),
         command("ok = IsDefined(Object(\"A1\"))", "ok")),
    case("fillcellsreaders", 1, command("B1 = 2", "B1"), command("q = B1 * 2"),
         command("FillCells(A1:B1, 3)", "A1", "B1"),
         command("ok = IsDefined(Object(\"q\"))", "ok", "A1", "B1")),
    case("fillcellsreaders", 2, command("B1 = 2", "B1"), command("q = B1 * 2", "q"),
         command("FillRow(1, {3, 3})", "A1", "B1", "q")),
    case("fillkind", 1, command("A1 = 3", "A1"), command("B1 = A1 + 1", "B1"),
         command("FillRow(1, {\"x\"})", "A1", "B1")),
    case("fillkind", 2, command("A1 = 3", "A1"), command("B1 = A1 + 1", "B1"),
         command("C1 = 2 B1", "C1"), command("FillRow(1, {(1, 2)})", "A1", "B1", "C1")),
    case("fillkind", 3, command("A1 = 3", "A1"), command("B1 = A1 + 1"),
         command("FillCells(A1:A1, \"x\")", "A1"), command("ok = IsDefined(Object(\"B1\"))", "ok")),
]

Path(__file__).with_name("spreadsheet_fills2.json").write_text(
    json.dumps({"cases": cases}, indent=2) + "\n", encoding="utf-8"
)
