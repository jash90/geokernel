#!/usr/bin/env python3
"""The modes of the spreadsheet toolbar: objects made of a range, and the
results of sum, mean, count, min and max beside it."""

import json
from pathlib import Path

UNDO = {"action": "undo"}
REDO = {"action": "redo"}


def edits(**cells):
    return [
        {"action": "edit", "cell": cell, "input": source}
        for cell, source in cells.items()
    ]


def create(mode, first, last, **options):
    return {"action": "create", "mode": mode, "cell": first, "target": last, **options}


def auto(mode, first, last, **options):
    return {"action": "auto", "mode": mode, "cell": first, "target": last, **options}


TABLE = edits(A1="1", B1="4", A2="2", B2="7", A3="3", B3="-5")
CASES = {
    # list: the order of the scan, empty cells, copies of the values
    "list-rows": TABLE + [create("list", "A1", "B3"), *edits(A2="20"), UNDO, UNDO, REDO],
    "list-columns": TABLE + [create("list", "A1", "B3", by_column=True), create("list", "B3", "A2")],
    "list-empty-cells": edits(A1="1", A3="3", C3="x") + [create("list", "A1", "C4")],
    "list-values": TABLE + [create("list", "A1", "B2", by_value=True), *edits(A1="9")],
    "list-kinds": edits(A1="=(1,2)", A2='="t"', A3="=true") + [create("list", "A1", "A3")],
    "list-lists": edits(A1="={1,2}", A2="={3,4}") + [create("list", "A1", "A2")],
    "list-formulas": edits(A1="2", A2="=A1^2", A3="=1/3") + [create("list", "A1", "A3"), *edits(A1="5")],
    # matrix
    "matrix": TABLE + [create("matrix", "A1", "B3"), *edits(B2="0"), UNDO, UNDO, REDO],
    "matrix-transposed": TABLE + [create("matrix", "A1", "B3", transpose=True)],
    "matrix-values": TABLE + [create("matrix", "A1", "B2", by_value=True), *edits(A1="9")],
    "matrix-row": TABLE + [create("matrix", "A1", "B1")],
    "matrix-column": TABLE + [create("matrix", "A1", "A3")],
    "matrix-formulas": edits(A1="=1/3", B1="=A1+1") + [create("matrix", "A1", "B1", by_value=True)],
    # list of points
    "points-columns": TABLE + [create("list_of_points", "A1", "B3"), *edits(A2="20"), UNDO, UNDO, REDO],
    "points-swapped": TABLE + [create("list_of_points", "A1", "B3", right_to_left=True)],
    "points-values": TABLE + [create("list_of_points", "A1", "B3", by_value=True), *edits(A1="9")],
    "points-rows": edits(A1="1", B1="2", C1="3", D1="4", A2="5", B2="6", C2="7", D2="8")
    + [create("list_of_points", "A1", "D2")],
    "points-rows-swapped": edits(A1="1", B1="2", C1="3", A2="5", B2="6", C2="7")
    + [create("list_of_points", "A1", "C2", right_to_left=True)],
    "points-square": edits(A1="1", B1="2", A2="3", B2="4") + [create("list_of_points", "A1", "B2")],
    "points-gaps": edits(A1="1", B1="4", A2="2", A3="3", B3="word", A4="5", B4="6")
    + [create("list_of_points", "A1", "B5")],
    "points-angles": edits(A1="1", B1="=45°", A2="2", B2="3") + [create("list_of_points", "A1", "B2")],
    "points-labels": edits(A1="1", B1="4", A2="2", B2="7")
    + [
        {"action": "command", "input": "A = (1, 1)", "observe": ["A"]},
        {"action": "command", "input": "list1 = {1}", "observe": ["list1"]},
        create("list_of_points", "A1", "B2"),
        create("list_of_points", "A1", "B2"),
    ],
    # table text
    "table-text": TABLE + [create("table_text", "A1", "B3"), *edits(A2="20"), UNDO, UNDO, REDO],
    "table-text-transposed": TABLE + [create("table_text", "A1", "B3", transpose=True)],
    "table-text-values": TABLE + [create("table_text", "A1", "B2", by_value=True), *edits(A1="9")],
    "table-text-texts": edits(A1="name", B1="word", A2="p", B2="=1/3") + [create("table_text", "A1", "B2")],
    # polyline
    "polyline": TABLE + [create("polyline", "A1", "B3"), *edits(A2="20"), UNDO, UNDO, REDO],
    "polyline-swapped": TABLE + [create("polyline", "A1", "B3", right_to_left=True)],
    "polyline-values": TABLE + [create("polyline", "A1", "B3", by_value=True), *edits(A1="9")],
    "polyline-rows": edits(A1="1", B1="2", C1="3", A2="5", B2="6", C2="7")
    + [create("polyline", "A1", "C2")],
    "polyline-twice": TABLE + [create("polyline", "A1", "B3"), create("polyline", "A1", "B2")],
}
AUTO_TABLE = edits(A1="1", B1="4", C1="2.5", A2="2", B2="7", C2="-1", A3="3", B3="-5", C3="8")
for mode in ("sum", "mean", "count", "min", "max"):
    CASES[f"{mode}-column"] = AUTO_TABLE + [auto(mode, "A1", "A3"), *edits(A2="20"), UNDO, UNDO, REDO]
    CASES[f"{mode}-row"] = AUTO_TABLE + [auto(mode, "A1", "C1")]
    CASES[f"{mode}-block"] = AUTO_TABLE + [auto(mode, "A1", "B3")]
    CASES[f"{mode}-block-shift"] = AUTO_TABLE + [auto(mode, "A1", "B3", shift=True)]
    CASES[f"{mode}-target"] = AUTO_TABLE + [
        {"action": "auto_target", "mode": mode, "at": "E5", "cell": "A1", "target": "C3"}
    ]
CASES |= {
    "auto-empty-last-row": AUTO_TABLE + [auto("sum", "A1", "B5")],
    "auto-empty-last-row-one": AUTO_TABLE + [auto("sum", "A1", "B4")],
    "auto-empty-last-column": AUTO_TABLE + [auto("sum", "A1", "D1")],
    "auto-row-shift": AUTO_TABLE + [auto("mean", "A2", "C2", shift=True)],
    "auto-column-shift": AUTO_TABLE + [auto("mean", "A1", "A3", shift=True)],
    "auto-partly-empty": edits(A1="1", A3="3", B2="4") + [auto("count", "A1", "B3")],
    "auto-texts": edits(A1="1", A2="word", A3="3") + [auto("count", "A1", "A3"), auto("sum", "A1", "A3")],
    "auto-replaces": AUTO_TABLE + edits(A4="12") + [auto("max", "A1", "A3"), UNDO],
    "auto-replaces-used": AUTO_TABLE + edits(A4="12", E1="=A4+1") + [auto("max", "A1", "A3"), UNDO],
    "auto-fixed": AUTO_TABLE
    + edits(A4="12", C4="5")
    + [{"action": "fix", "cell": "A4"}, auto("sum", "A1", "C3")],
    "auto-single": AUTO_TABLE + [auto("sum", "B2", "B2")],
    "auto-single-in-range": AUTO_TABLE
    + [{"action": "auto_target", "mode": "sum", "at": "B2", "cell": "A1", "target": "C3"}],
    "auto-target-used": AUTO_TABLE
    + edits(E5="3", F5="=E5+1")
    + [{"action": "auto_target", "mode": "mean", "at": "E5", "cell": "A1", "target": "A3"}, UNDO],
    "auto-repeated": AUTO_TABLE + [auto("sum", "A1", "A3"), auto("sum", "A1", "A4"), *edits(A1="10")],
    "auto-formulas": edits(A1="2", A2="=A1^2", A3="=A2+1") + [auto("sum", "A1", "A3"), *edits(A1="3")],
    "auto-points": edits(A1="=(1,2)", A2="=(3,4)") + [auto("sum", "A1", "A2")],
}

TOPICS = {"list": "modelist", "matrix": "modematrix", "points": "modepoints",
          "table": "modetabletext", "polyline": "modepolyline", "auto": "modeauto"}
cases = []
counts = {}
for name, actions in CASES.items():
    kind = name.split("-")[0]
    topic = TOPICS.get(kind, f"mode{kind}")
    counts[topic] = counts.get(topic, 0) + 1
    cases.append(
        {
            "id": f"spreadsheet-{topic}-{counts[topic]:03d}",
            "group": "spreadsheet",
            "script": [],
            "steps": [{"action": "initial"}],
            "spreadsheet": actions,
        }
    )
Path(__file__).with_name("spreadsheet_modes.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
