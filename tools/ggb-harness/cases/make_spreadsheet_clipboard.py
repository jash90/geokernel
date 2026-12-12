#!/usr/bin/env python3
"""Clipboard text and internal paste of spreadsheet values."""

import json
from pathlib import Path


def action(name, cell):
    return {"action": name, "cell": cell, "target": cell}


definitions = [
    'A1 = "abc" + (UnicodeToLetter(34)) + "def"',
    "A1 = 1E20",
    'A1 = {"a0", "b0"}',
    'A1 = "version 1.20"',
]

cases = [
    {
        "id": f"spreadsheet-clipboard-{i:03d}",
        "group": "spreadsheet",
        "script": [source],
        "steps": [{"action": "initial"}],
        "spreadsheet": [
            action("copy", "A1"),
            action("paste", "B1"),
        ],
    }
    for i, source in enumerate(definitions, 1)
]

Path(__file__).with_name("spreadsheet_clipboard.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
