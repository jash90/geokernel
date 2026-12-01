#!/usr/bin/env python3
"""Tracing objects to the spreadsheet: the rows a drag or a frame writes,
the options of the trace dialog, the row limit and the column reset."""

import json
from pathlib import Path

UNDO = {"action": "undo"}
REDO = {"action": "redo"}
RELOAD = {"action": "reload"}


def command(source, *observe):
    return {"action": "command", "input": source, "observe": list(observe)}


def edit(cell, source):
    return {"action": "edit", "cell": cell, "input": source}


def trace(label, **options):
    return {"action": "trace", "object": label, **options}


def option(label, mode, value):
    return {"action": "trace_option", "object": label, "mode": mode, "value": value}


def move(label, *samples, action="trace_move"):
    return {"action": action, "object": label,
            "samples": [list(s) if isinstance(s, tuple) else [s] for s in samples]}


def erase(label):
    return {"action": "trace_erase", "object": label}


def remove(label):
    return {"action": "trace_remove", "object": label}


def pause(value):
    return {"action": "trace_pause", "value": value}


def delete(first, last, columns=False):
    return {"action": "delete", "cell": first, "target": last, "columns": columns}


A = command("A = (1, 2)", "A")
N = command("n = 1", "n")
CASES = {
    "point-drag": [A, trace("A"), move("A", (2, 3), (2.5, 3.25), (-1, 1 / 3)), UNDO, REDO],
    "point-two-drags": [A, trace("A"), move("A", (2, 3), (4, 5)), move("A", (6, 7)), UNDO, UNDO],
    "point-reload": [A, trace("A"), move("A", (2, 3), (4, 5)), RELOAD, move("A", (6, 7)), UNDO],
    "point-used-columns": [A, edit("A1", "1"), edit("C2", "x"), trace("A"), move("A", (2, 3))],
    "point-placed": [A, trace("A", start_column=3, start_row=4), move("A", (2, 3), (4, 5))],
    "point-undefined": [A, N, command("B = (1 / n, n)", "B"), trace("B"), move("n", 2, 0, 1)],
    "point-dependent": [A, command("M = Midpoint(A, (0, 0))", "M"), trace("M"), move("A", (2, 4), (4, 6))],
    "point-polar": [command("P = (2; 45°)", "P"), trace("P"), move("P", (1, 1), (0, 3))],
    "point-relabelled-column": [A, trace("A"), N, trace("n"), move("A", (2, 3)), move("n", 4, 5)],
    "number-slider": [N, trace("n"), move("n", 2, 3, 3.5), UNDO, REDO],
    "number-dependent": [N, command("m = n^2 / 3", "m"), trace("m"), trace("n"), move("n", 2, 3)],
    "number-angle": [command("t = 30°", "t"), trace("t"), move("t", 0.5, 1)],
    "number-segment": [A, command("s = Segment((0, 0), A)", "s"), trace("s"), move("A", (3, 4), (6, 8))],
    "number-frames": [N, trace("n"), move("n", 2, 3, action="trace_animate"), move("n", 4), UNDO],
    "number-range": [N, trace("n"), edit("B1", "=Sum(A2:A5)"), move("n", 2, 3), move("n", 4)],
    "vector-drag": [A, command("v = Vector(A)", "v"), trace("v"), move("A", (3, 4))],
    "list-values": [A, N, command("l = {A, n}", "l"), trace("l"), move("A", (3, 4)), move("n", 5)],
    "list-copies": [N, command("l = Sequence(k n, k, 1, 3)", "l"), trace("l"), move("n", 2, 3)],
    "label-hidden": [A, trace("A"), option("A", "show_label", False), move("A", (2, 3), (4, 5))],
    "label-removed-later": [A, trace("A"), move("A", (2, 3)), option("A", "show_label", False), move("A", (4, 5))],
    "limit-rows": [N, trace("n"), option("n", "rows", 3), option("n", "row_limit", True),
                   move("n", 2, 3, 4, 5, 6), move("n", 7), UNDO],
    "limit-one-row": [N, trace("n"), option("n", "rows", 1), option("n", "row_limit", True), move("n", 2, 3, 4)],
    "limit-point": [A, trace("A"), option("A", "row_limit", True), option("A", "rows", 2),
                    move("A", (1, 1), (2, 2), (3, 3))],
    "limit-no-label": [N, trace("n"), option("n", "show_label", False), option("n", "rows", 2),
                       option("n", "row_limit", True), move("n", 2, 3, 4)],
    "limit-start-row": [N, trace("n"), option("n", "start_row", 4), option("n", "rows", 2),
                        option("n", "row_limit", True), move("n", 2, 3, 4)],
    "reset-column": [N, trace("n"), option("n", "column_reset", True), move("n", 2, 3), move("n", 4, 5), move("n", 6)],
    "reset-point": [A, trace("A"), option("A", "column_reset", True), move("A", (2, 3)), move("A", (4, 5), (6, 7)), UNDO],
    "reset-dependent": [N, command("m = 2 n", "m"), trace("m"), option("m", "column_reset", True), move("n", 2), move("n", 3)],
    "copy-point": [A, trace("A"), option("A", "copy", True), move("A", (2, 3), (4, 5))],
    "copy-number": [N, trace("n"), option("n", "copy", True), move("n", 2, 3)],
    "copy-limit": [A, trace("A"), option("A", "copy", True), option("A", "rows", 2),
                   option("A", "row_limit", True), move("A", (2, 3), (4, 5), (6, 7))],
    "collect-number": [N, trace("n"), option("n", "trace_list", True), move("n", 2, 3), move("n", 4)],
    "collect-point": [A, trace("A"), option("A", "trace_list", True), move("A", (2, 3), (4, 5))],
    "collect-limit": [N, trace("n"), option("n", "trace_list", True), option("n", "rows", 2),
                      option("n", "row_limit", True), move("n", 2, 3, 4)],
    "collect-no-label": [N, trace("n"), option("n", "trace_list", True), option("n", "show_label", False), move("n", 2, 3)],
    "erase-rows": [A, trace("A"), move("A", (2, 3), (4, 5)), erase("A"), move("A", (6, 7))],
    "erase-collected": [N, trace("n"), option("n", "trace_list", True), move("n", 2, 3), erase("n"), move("n", 4)],
    "remove-trace": [A, trace("A"), move("A", (2, 3)), remove("A"), move("A", (4, 5)), trace("A"), move("A", (6, 7))],
    "pause-all": [N, trace("n"), move("n", 2), pause(True), move("n", 3), pause(False), move("n", 4)],
    "delete-some": [N, trace("n"), move("n", 2, 3, 4), delete("A3", "A4"), move("n", 5)],
    "delete-middle": [N, trace("n"), move("n", 2, 3, 4), delete("A3", "A3"), move("n", 5)],
    "delete-head": [N, trace("n"), move("n", 2, 3), delete("A1", "A2"), move("n", 5)],
    "delete-column": [N, trace("n"), move("n", 2, 3), delete("A1", "A100", columns=True), move("n", 5)],
    "edit-row": [N, trace("n"), move("n", 2, 3), edit("A2", "9"), move("n", 4), edit("A5", "x"), move("n", 5)],
    "reopen-limit": [N, trace("n"), option("n", "rows", 2), option("n", "row_limit", True),
                     move("n", 2, 3, 4), RELOAD, move("n", 5), UNDO, move("n", 6)],
    "reopen-reset": [A, trace("A"), option("A", "column_reset", True), move("A", (2, 3)), UNDO, REDO,
                     move("A", (4, 5)), RELOAD, move("A", (6, 7))],
    "reopen-paused": [N, trace("n"), pause(True), RELOAD, move("n", 2), pause(False)],
    "reopen-removed": [N, trace("n"), move("n", 2), remove("n"), UNDO, REDO, UNDO, move("n", 3), RELOAD, move("n", 4)],
    "reopen-option": [N, trace("n"), move("n", 2), option("n", "show_label", False), UNDO, move("n", 3)],
    "start-row": [N, trace("n"), move("n", 2), option("n", "start_row", 3), move("n", 4)],
}

cases = []
counts = {}
for name, actions in CASES.items():
    topic = "trace" + name.split("-")[0]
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
Path(__file__).with_name("spreadsheet_traces.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
