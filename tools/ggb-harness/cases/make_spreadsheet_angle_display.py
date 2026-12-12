#!/usr/bin/env python3
"""Sexagesimal angles as displayed in the spreadsheet."""

import json
from pathlib import Path


xml = (
    '<geogebra format="5.0"><kernel><angleUnit val="degreesMinutesSeconds"/></kernel>'
    '<spreadsheetView><spreadsheetColumn id="0" width="70"/>'
    '<layout showGrid="true"/></spreadsheetView>'
    '<construction/></geogebra>'
)

case = {
    "id": "spreadsheet-angledisplay-001",
    "group": "spreadsheet",
    "script": [],
    "steps": [{"action": "initial"}],
    "spreadsheet": [
        {"action": "load", "input": xml},
        {"action": "edit", "cell": "A1", "input": "=30.25°"},
        {"action": "edit", "cell": "A2", "input": "={30.25°, 90°}"},
        {"action": "reload"},
    ],
}

Path(__file__).with_name("spreadsheet_angle_display.json").write_text(
    json.dumps({"cases": [case]}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
