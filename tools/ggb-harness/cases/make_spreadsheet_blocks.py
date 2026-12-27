#!/usr/bin/env python3
"""Block edits of the spreadsheet: the fill handle, the clipboard, deletes,
inserted and deleted rows and columns, and imported text."""

import json
from pathlib import Path

UNDO = {"action": "undo"}
REDO = {"action": "redo"}


def edits(**cells):
    return [
        {"action": "edit", "cell": cell, "input": source}
        for cell, source in cells.items()
    ]


def block(action, first, last=None, **options):
    return {"action": action, "cell": first, "target": last or first, **options}


def fill(first, last, at, at_end):
    return block("fill", first, last, at=at, at_end=at_end)


def paste(first, last=None, text=None):
    return block("paste", first, last, **({} if text is None else {"input": text}))


def command(source, *observe):
    return {"action": "command", "input": source, "observe": list(observe)}


def fix(cell):
    return {"action": "fix", "cell": cell}


def imported(text, csv=True):
    return {"action": "import", "input": text, "csv": csv}


FORMULAS = edits(A1="2", B1="=A1+1", C1="=$A1+A$1+$A$1")
GRID = edits(A1="1", B1="4", A2="2", B2="7", A3="=A1+A2", B3="=B1+A1")


def slider_end(zero, unit, deletion):
    """The cell at the end of a slider goes: the slider and `d` stay."""
    pushed = command("SetValue(w, 5)", "w", "d")
    return [
        *edits(A1="2" + unit, A2="3" + unit, B1="=A1"),
        command(f"w = Slider({zero}, A1)", "w"),
        command("d = 2 w", "d"),
        command(f"SetValue(w, 1{unit})", "w", "d"),
        # only an edit stores the step that undo goes back to
        *edits(D4="1"),
        deletion,
        UNDO,
        REDO,
        pushed,
    ]


# A new locus moves its point.
HYPERBOLA = [command(line) for line in ("A = (1, 1)", "B = (4, 2)", "f = Hyperbola(A, B, 1)", "s = 0.0004", "t = 0.9996")]
FIRST = [command("C2 = Point(f, s)"), command("X = (x(C2) + 1, y(C2))"), command("L = Locus(X, C2)", "X")]
SECOND = [command("C3 = Point(f, t)"), command("Y = (x(C3) + 1, y(C3))"), command("M = Locus(Y, C3)", "Y")]
# The older locus follows `C2`, and not the point that the newer one moved.
OLDER = [
    command(line)
    for line in (
        "A = (1, 1)", "B = (4, 2)", "C1 = Hyperbola(A, B, 1)", "C2 = 1", "s = 0.0004", "P = Point(C1, s)",
        "X = (x(P) + 1, y(P))", "J = (0, 0)", "j = Circle(J, 1)", "S = Point(j)", "R = S + (x(P), C2)",
        "O = Locus(R, S)", "L = Locus(X, P)",
    )
]
CONDITION = [command("Z = (5, 5)"), command("SetConditionToShowObject(Z, x(C2) < 5)")]
# The tangents were undefined when the file was read.
TANGENTS = [
    command(line)
    for line in ("N = (0, 0)", "c = Circle(N, 1)", "C1 = (2, 0.5)", "g = Tangent(C1, c)", "SetCoords(C1, 0, 0.5)")
] + [{"action": "reload"}]

CASES = {
    # the fill handle
    "fill-down": FORMULAS + edits(A2="10", A3="20") + [fill("B1", "C1", "B2", "C3"), *edits(A2="11"), UNDO, UNDO, REDO],
    "fill-right": edits(A1="2", A2="=A1+1", A3="=$A1+A$1") + [fill("A2", "A3", "B2", "C3")],
    "fill-up": edits(A4="2", B4="=A4+1", A3="7") + [fill("B4", "B4", "B2", "B3")],
    "fill-left": edits(D1="2", D2="=D1+1", C1="5") + [fill("D2", "D2", "B2", "C2")],
    "fill-last-row": edits(A1="1", A2="5", A3="9") + [fill("A1", "A3", "A4", "A6")],
    "fill-first-row": edits(A4="1", A5="5", A6="9") + [fill("A4", "A6", "A1", "A3")],
    "fill-series-down": edits(A1="1", A2="3", B1="10", B2="9") + [fill("A1", "B2", "A3", "B6"), *edits(A2="7"), UNDO, UNDO, REDO],
    "fill-series-up": edits(A5="1", A6="3") + [fill("A5", "A6", "A1", "A4")],
    "fill-series-right": edits(A1="1", B1="3") + [fill("A1", "B1", "C1", "F1")],
    "fill-series-left": edits(E1="1", F1="4") + [fill("E1", "F1", "A1", "D1")],
    "fill-series-fractions": edits(A1="0.1", A2="0.35") + [fill("A1", "A2", "A3", "A5")],
    "fill-series-formulas": edits(A1="2", A2="=A1^2") + [fill("A1", "A2", "A3", "A5"), *edits(A1="3")],
    "fill-series-points": edits(A1="=(1,2)", A2="=(2,5)") + [fill("A1", "A2", "A3", "A5")],
    "fill-series-functions": edits(A1="=x^2", A2="=2x") + [fill("A1", "A2", "A3", "A4")],
    "fill-series-lists": edits(A1="={1,2}", A2="={3,5}") + [fill("A1", "A2", "A3", "A5"), *edits(A2="={4,5}"), UNDO],
    "fill-series-vectors": edits(A1="=Vector((1,2))", A2="=Vector((2,5))") + [fill("A1", "A2", "A3", "A4")],
    "fill-series-matrices": edits(A1="={{1,2},{3,4}}", A2="={{2,2},{5,4}}") + [fill("A1", "A2", "A3", "A4")],
    "fill-series-text": edits(A1="1", A2="word") + [fill("A1", "A2", "A3", "A4")],
    "fill-series-gap": edits(A1="1", A2="2", B1="3") + [fill("A1", "B2", "A3", "B4")],
    "fill-series-fixed": edits(A1="1", A2="2", A4="50") + [fix("A4"), fill("A1", "A2", "A3", "A6")],
    "fill-fixed": edits(A1="1", A3="50") + [fix("A3"), fill("A1", "A1", "A2", "A5")],
    "fill-series-used": edits(A1="1", A2="2", A3="9", B3="=A3+1") + [fill("A1", "A2", "A3", "A4"), UNDO],
    "fill-used": edits(A1="1", A2="9", B2="=A2+1") + [fill("A1", "A1", "A2", "A3"), UNDO],
    "fill-edge": edits(B2="=A1+1", A1="3") + [fill("B2", "B2", "B1", "B1")],
    "fill-edge-left": edits(C2="=B1+A1", A1="3", B1="5") + [fill("C2", "C2", "B2", "B2")],
    "fill-texts": edits(A1="abc", A2='="x" + B1', B1="4") + [fill("A1", "A1", "C1", "C1"), fill("A2", "A2", "A3", "A4")],
    "fill-number-text": edits(A1='="12"') + [fill("A1", "A1", "A2", "A3")],
    "fill-kinds": edits(A1="=(1,2)", B1="=true", C1="={1,2}", D1="=x^2+1") + [fill("A1", "D1", "A2", "D3")],
    "fill-angles": edits(A1="=45°", B1="45°") + [fill("A1", "B1", "A2", "B3")],
    "fill-precise": edits(A1="1.23456789012345") + [fill("A1", "A1", "A2", "A2")],
    "fill-ranges": edits(A1="1", A2="2", A3="3", B1="=Sum(A1:A2)") + [fill("B1", "B1", "B2", "B2"), *edits(A3="10")],
    "fill-lists": edits(A1="1", A2="2", A3="3", B1="={A1,A2}") + [fill("B1", "B1", "B2", "B2")],
    "fill-functions": edits(A1="=x^2", A2="=3x", B1="=A1(2)") + [fill("B1", "B1", "B2", "B2")],
    "fill-order": edits(A1="1", C1="3", B1="=(A1+C1)/2") + [fill("A1", "C1", "A2", "C3")],
    "fill-command": edits(A1="3", B1="4") + [
        command("A = (1, 1)", "A"), *edits(A2="5", B2="6", C1="=Circle(A, A1)", D1="=Sum({A1, B1})"), fill("C1", "D1", "C2", "D2")],
    "fill-empty": edits(B1="4") + [fill("A1", "B1", "A2", "B3")],
    # copy and paste inside the sheet
    "copy-formula": FORMULAS + edits(A2="10") + [block("copy", "B1", "C1"), paste("B2"), *edits(A2="11"), UNDO, UNDO, REDO],
    "copy-block": GRID + [block("copy", "A1", "B3"), paste("D5")],
    "copy-tiled": edits(A1="1", A2="=A1+1") + [block("copy", "A1", "A2"), paste("C1", "D4")],
    "copy-cropped": edits(A1="1", A2="=A1+1", A3="5") + [block("copy", "A1", "A3"), paste("C1", "C2")],
    "copy-overflow": edits(A1="1", A2="=A1+1") + [block("copy", "A1", "A2"), paste("C1", "C3")],
    "copy-overlap": edits(A1="1", A2="2", A3="3") + [block("copy", "A1", "A3"), paste("A2")],
    "copy-self": edits(A1="1", A2="2") + [block("copy", "A1", "A2"), paste("A1")],
    "copy-changed": edits(A1="1") + [block("copy", "A1"), *edits(A1="8"), paste("B1")],
    "copy-deleted": edits(A1="1", A2="=A1+1") + [block("copy", "A1", "A2"), block("delete", "A1", "A2"), paste("C1")],
    "copy-used": edits(A1="1", B1="9", C1="=B1+1") + [block("copy", "A1"), paste("B1"), UNDO],
    "copy-empty": edits(A1="1", B1="5", B2="6") + [block("copy", "A1", "A2"), paste("B1")],
    "copy-left": edits(A1="1", B1="2", C1="=A1+B1") + [block("copy", "C1"), paste("B2"), paste("A3")],
    "copy-fixed-cell": edits(A1="1", B1="9") + [fix("B1"), block("copy", "A1"), paste("B1")],
    "copy-text": edits(A1="abc", A2='="x" + 2') + [block("copy", "A1", "A2"), paste("B1")],
    "copy-order": edits(A1="1", C1="3", B1="=(A1+C1)/2") + [block("copy", "A1", "C1"), paste("A2")],
    "copy-twice": edits(A1="=2+3", B1="=A1") + [block("copy", "B1"), paste("C1"), paste("D1")],
    "copy-point": edits(A1="=(1,2)", A2="=A1+(1,1)") + [block("copy", "A1", "A2"), paste("B1"), *edits(B1="=(5,5)")],
    # cut
    "cut-value": edits(A1="1", B1="=A1+1") + [block("cut", "A1"), paste("C1"), UNDO, UNDO],
    "cut-formula": edits(A1="1", B1="=A1+1") + [block("cut", "B1"), paste("C3"), *edits(A1="4")],
    "cut-block": GRID + [block("cut", "A1", "B3"), paste("D1")],
    "cut-fixed": edits(A1="1", A2="2") + [fix("A2"), block("cut", "A1", "A2"), paste("C1")],
    "cut-long": edits(A1="=1/3", A2="=2.50", A3="=10", A4="=100.25") + [block("cut", "A1", "A4"), paste("C1")],
    "cut-kinds": edits(A1="=(1,2)", A2="abc", A3="=false", A4="=true", A5="=x^2", A6="=45°")
    + [block("cut", "A1", "A6"), paste("C1")],
    # text from outside
    "paste-tabs": [paste("B2", text="1\t2\n3\t4"), UNDO, REDO],
    "paste-commas": [paste("A1", text="1,2\n3,4\n")],
    "paste-semicolons": [paste("A1", text="1;2\n3;4")],
    "paste-decimals": [paste("A1", text="0,5\t1,234\t-12,345,678\n1.5\t3,4567\t0,123")],
    "paste-formulas": edits(E1="5") + [paste("A1", text="=E1+1\tE1+1\t=x^2")],
    "paste-texts": [paste("A1", text="abc\t(1,2)\ttrue\n\"q\"\t'a'\ta b")],
    "paste-numbers": [paste("A1", text="1E3\t-2\t+3\t.5\t45°\t20%\t1e3\t−4")],
    "paste-empty": edits(A1="1", B1="2", A2="3", C1="=B1+1") + [paste("A1", text="7\t\n\t8"), UNDO],
    "paste-ragged": edits(C1="9", C2="9") + [paste("A1", text="1\t2\t3\n4")],
    "paste-tiled": [paste("A1", "D4", text="1\t2\n3\t4")],
    "paste-tiled-partly": [paste("A1", "C3", text="1\t2\n3\t4")],
    "paste-small-selection": [paste("A1", "A1", text="1\t2\n3\t4")],
    "paste-quotes": [paste("A1", text='"a,b",c\n"x\ny",3\n\'d\',4')],
    "paste-quoted-numbers": [paste("A1", text='"1","2,5"\n"=1+2",3')],
    "paste-spaces": [paste("A1", text=" 1 ,  2\n a , b")],
    "paste-returns": [paste("A1", text="1,2\r\n3,4\r5,6\r\n")],
    "paste-blank-lines": edits(A2="9") + [paste("A1", text="1\n\n2\n")],
    "paste-over": edits(A1="1", B1="=A1+1") + [paste("A1", text="5"), UNDO],
    "paste-over-formula": edits(C1="2", A1="=C1^2", B1="=A1+1") + [paste("A1", text="5")],
    "paste-fixed": edits(A1="1") + [fix("A1"), paste("A1", text="5\t6")],
    # delete
    "delete-block": GRID + [block("delete", "A1", "B2"), UNDO, REDO],
    "delete-used": edits(A1="1", A2="2", C1="=A1+A2", D1="=C1") + [block("delete", "A1", "A2"), UNDO],
    "delete-fixed": edits(A1="1", A2="2", A3="3") + [fix("A2"), block("delete", "A1", "A3"), UNDO],
    "delete-watched": edits(A1="1", A2="2", B1="=Sum(A1:A2)") + [block("delete", "A2"), UNDO],
    "delete-objects": edits(A1="1", A2="=(A1,2)") + [command("s = Segment(A2, (0, 0))"), block("delete", "A1", "A2")],
    "delete-nothing": edits(A1="1") + [block("delete", "C1", "D4"), UNDO],
    "delete-slider-end": slider_end("0", "", block("delete", "A1")),
    "delete-angle-slider-end": slider_end("0°", "°", block("delete", "A1", "B2")),
    # inserted rows and columns
    "insert-left": GRID + [block("insert_left", "A1"), *edits(B1="10"), UNDO, UNDO, REDO],
    "insert-right": GRID + [block("insert_right", "A1", "A3")],
    "insert-above": GRID + [block("insert_above", "A2"), *edits(A3="10"), UNDO, UNDO, REDO],
    "insert-below": GRID + [block("insert_below", "A2", "B2")],
    "insert-wide": GRID + [block("insert_left", "A1", "B1")],
    "insert-outside": GRID + [block("insert_left", "E1"), block("insert_above", "A9")],
    "insert-absolute": edits(A1="2", B1="=$A$1+A$1+$A1") + [block("insert_above", "A1"), block("insert_left", "A1"), *edits(B2="3")],
    "insert-range": edits(A1="1", A2="2", A3="3", C1="=Sum(A1:A3)") + [block("insert_above", "A2"), *edits(A2="100"), UNDO, UNDO],
    "insert-range-edge": edits(A1="1", A2="2", A3="3", C5="=Sum(A1:A3)") + [block("insert_above", "A1"), *edits(A1="100")],
    "insert-objects": edits(A1="1", B1="2") + [command("P = (A1, B1)", "P"), command("t = \"v \" + A1", "t"),
                                               block("insert_left", "A1"), *edits(B1="7")],
    "insert-list": edits(A1="1", A2="2", A3="3") + [command("L = A1:A3", "L"), block("insert_above", "A2"), *edits(A2="9"), UNDO],
    "insert-fixed": edits(A1="1", A2="2") + [fix("A2"), block("insert_above", "A1")],
    "insert-texts": edits(A1="A2", A2='="A1"', B1="=A1 + A2") + [block("insert_above", "A1")],
    "insert-function": edits(A1="=x^2", B1="=A1(3)") + [block("insert_above", "A1")],
    "insert-twice": GRID + [block("insert_above", "A1"), block("insert_above", "A1"), UNDO, REDO],
    "insert-then-edit": GRID + [block("insert_above", "A2"), *edits(A2="=A1*3", A4="=A2+A3"), block("delete_rows", "A2"), UNDO],
    # deleted rows and columns
    "remove-column": GRID + [block("delete_columns", "A1"), UNDO, REDO],
    "remove-free-column": edits(A1="1", B1="5", C1="=A1+1") + [block("delete_columns", "B1"), *edits(A1="9"), UNDO, UNDO],
    "remove-columns": edits(A1="1", B1="5", C1="6", D1="=A1+1") + [block("delete_columns", "B1", "C1")],
    "remove-row": GRID + [block("delete_rows", "A3"), UNDO],
    "remove-free-row": edits(A1="1", A2="5", A3="=A1+1") + [block("delete_rows", "A2"), *edits(A1="9"), UNDO, UNDO],
    "remove-rows": edits(A1="1", A2="5", A3="6", A4="=A1+1", B4="x") + [block("delete_rows", "A2", "A3")],
    "remove-fixed": edits(A1="1", A2="5", A3="7") + [fix("A2"), block("delete_rows", "A2")],
    "remove-range": edits(A1="1", A2="2", A3="3", A4="4", C1="=Sum(A1:A4)") + [block("delete_rows", "A2"), UNDO],
    "remove-range-end": edits(A1="1", A2="2", A3="3", C1="=Sum(A1:A3)") + [block("delete_rows", "A3"), UNDO],
    "remove-objects": edits(A1="1", A2="5", A3="2") + [command("P = (A1, A3)", "P"), block("delete_rows", "A2"), *edits(A2="8")],
    "remove-slider-end": slider_end("0", "", block("delete_rows", "A1")),
    "remove-angle-slider-end": slider_end("0°", "°", block("delete_columns", "A1")),
    # imported files
    "import-csv": edits(A1="9", D9="3", E1="=D9") + [imported("1,2\n3,4\n"), UNDO, REDO],
    "import-tabs": [imported("a\tb\n1\t2,5\n")],
    "import-semicolons": [imported("a;b\n1;2\n")],
    "import-fixed": edits(A1="9", B1="8", C5="7") + [fix("B1"), imported("1,2\n3,4")],
    "import-quotes": [imported('name,"x, y"\n"c",0.5\n')],
    "import-empty": edits(A1="9") + [imported("\n")],
    # The points that a locus moved stay where they are when their cells get other names.
    "insert-moved-points": HYPERBOLA + FIRST + SECOND + [block("insert_above", "C1")],
    "insert-moved-first": HYPERBOLA + FIRST + SECOND[:2] + [block("insert_above", "C1")],
    "insert-older-locus": OLDER + [block("insert_above", "C1"), command("Q = X", "O", "Q")],
    "insert-tangents": TANGENTS
    + [command("SetCoords(C1, 2, 0.5)"), block("insert_above", "C1"), command("SetCoords(C2, -2, 0.5)", "g_{1}", "g_{2}")],
    # Only `F1` moves, and the condition keeps what it was.
    "insert-condition-before": HYPERBOLA + FIRST[:2] + CONDITION + FIRST[2:] + edits(F1="3") + [block("insert_left", "F1")],
    "insert-condition-after": HYPERBOLA + FIRST + CONDITION
    + [command("SetCoords(A, 0.5, 1.25)")] + edits(F1="3") + [block("insert_left", "F1")],
    "insert-condition-renamed": HYPERBOLA + FIRST[:2] + CONDITION + FIRST[2:]
    + [command('Rename(Z, "W")')] + edits(F1="3") + [block("insert_left", "F1")],
    # Two cells of one row: the locus is drawn after the hyperbola got its name.
    "insert-older-row": [{**step, "input": step["input"].replace("C2", "D1")} for step in OLDER]
    + [block("insert_above", "C1"), command("Q = X", "O", "Q")],
    "remove-moved-points": HYPERBOLA + FIRST + SECOND + [block("delete_rows", "C1")],
}

cases = []
counts = {}
for name, actions in CASES.items():
    topic = f"block{name.split('-')[0]}"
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
Path(__file__).with_name("spreadsheet_blocks.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
