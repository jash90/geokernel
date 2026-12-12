#!/usr/bin/env python3
"""Pasting over cells that other cells read: a paste that changes the kind
of a cell, and a formula that would read itself (CopyPasteCut.pasteExternal
and pasteInternal)."""

import json
from pathlib import Path

UNDO = {"action": "undo"}


def edits(**cells):
    return [{"action": "edit", "cell": cell, "input": source} for cell, source in cells.items()]


def block(action, first, last=None, **options):
    return {"action": action, "cell": first, "target": last or first, **options}


def paste(first, last=None, text=None):
    return block("paste", first, last, **({} if text is None else {"input": text}))


CASES = [
    edits(A1="a", B1='=A1+"!"') + [paste("A1", text="5")],
    edits(A1="1", B1="=A1+1") + [paste("A1", text="=B1")],
    edits(A1="1", B1="=A1*2") + [paste("A1", text="(1,2)"), UNDO],
    edits(A1="1", B1="=A1+1", C1="t") + [block("copy", "C1"), paste("A1")],
    edits(A1="1", B1="=A1+1", C1="=B1*2") + [paste("A1", text="=C1")],
    edits(A1="1", B1="=A1+1") + edits(A1="=B1"),
    edits(A1="1", B1="=A1+1") + edits(A1="(1,2)"),
    edits(A1="1", B1="=A1+1") + edits(A1="t"),
]

cases = [
    {
        "id": f"spreadsheet-pastekind-{i:03d}",
        "group": "spreadsheet",
        "script": [],
        "steps": [{"action": "initial"}],
        "spreadsheet": actions,
    }
    for i, actions in enumerate(CASES, 1)
]
Path(__file__).with_name("spreadsheet_pastekind.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
