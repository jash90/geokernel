#!/usr/bin/env python3
"""Which objects of cells the graphics view draws and labels, which are
auxiliary and which are locked: typed into a cell, typed over another object,
copied (RelativeCopy), filled (CmdFillCells, CmdFillRow, CmdFillColumn),
pasted and imported, moved with their rows and columns, undone and reopened.
"""

import json
from pathlib import Path

UNDO = {"action": "undo"}
REDO = {"action": "redo"}
RELOAD = {"action": "reload"}
FLAGS = {"action": "observe_flags"}
EQUALS_REQUIRED = {"action": "equals_required"}
ORDER = {"action": "observe_order"}
AGAIN = [UNDO, REDO, RELOAD]


def edits(**cells):
    return [{"action": "edit", "cell": cell, "input": source} for cell, source in cells.items()]


def column(sources, letter="A", first=1):
    return edits(**{f"{letter}{row}": source for row, source in enumerate(sources, first)})


def command(source):
    return {"action": "command", "input": source, "observe": []}


def block(action, first, last=None, **options):
    return {"action": action, "cell": first, "target": last or first, **options}


def fill(first, last, at, at_end):
    return block("fill", first, last, at=at, at_end=at_end)


def paste(text, first, last=None):
    return block("paste", first, last, input=text)


def toggle(first, last=None):
    """The entry Show Object of the menu of the sheet."""
    return [block("show_object", first, last)]


def hide(*cells):
    return [{"action": "visibility", "cell": cell} for cell in cells]


def show(*cells):
    return [{"action": "show", "cell": cell} for cell in cells]


def groups(items, size):
    items = list(items)
    return [items[at:at + size] for at in range(0, len(items), size)]


# One source for each kind of object, with the number n of `INPUTS`.
KINDS = {
    "number": "4", "sum": "=n+1", "point": "(1,2)", "dependent point": "=(n,2)", "truth": "true", "text": '"abc"',
    "no formula": "abc def", "dependent text": '="t"+n', "angle": "30°", "line": "y=x+1", "dependent line": "y=x+n",
    "conic": "x^2+y^2=9", "function": "=x^2", "list": "={1,2}", "dependent list": "={n,(1,2)}",
    "segment": "=Segment((0,0),(1,1))", "vector": "=Vector((1,1))", "area": "=Integral(x,0,1)", "slider": "=Slider(0,5)",
    "inequality": "y<x",
}
MORE = [
    "=1+3", "(1;30°)", "1+2i", "=1<2", "=30°+10°", "={(1,2),(3,4)}", "=Circle((0,0),1)", "=Sequence(i,i,1,3)",
    "=x y", "=Ray((0,0),(1,1))", "=Midpoint((0,0),(2,2))", "=Angle((1,0),(0,0),(0,1))",
    "=Slope(y=2x)", "=BarChart({1,2},{3,4})", '=Text("a")', "=Length({1,2})", "?", "=n/0", "=xAxis", "x=3",
    "=Polynomial({(0,0),(1,1)})", "=Function(x,0,1)", "=If(x>0,x)", "=(1,2)+(2,3)", "=Dilate((1,2),2)",
    "=TableText({1,2})", '=""', "=n", "=n<4", "=Cross((1,2),(3,4))",
]
INPUTS = [command("n = 3")]
# An undo step with the number, which a command stores none of.
FIRST = INPUTS + edits(H9="1")
VALUES = list(KINDS.values())
# Points that only a new object can replace, and the kinds of inequalities.
MADE_POINTS = ["=Midpoint((0,0),(2,2))", "=Intersect(x^2+y^2=4,y=x)", "=(n,2)", "=Point(y=x)"]
INEQUALITIES = ["=x>2", "y<x", "=x>2 && x<5"]
RETYPED = ["number", "sum", "point", "truth", "text", "no formula", "angle", "line", "function", "list",
           "dependent list", "segment", "area", "slider"]


# A constant function prints its sum, an area leaves the sum over it drawn, and
# a slider keeps the value of the number under it. The file of a list of
# numbers holds no flags. Left out (DIFFERENCES.md, "Definitions typed over a
# used cell").
APART = {("function", "sum"), ("area", "sum"), ("sum", "slider"), ("number", "slider"), ("slider", "list")}


def over(old):
    """Each kind typed over a cell of the kind `old`."""
    new = [KINDS[kind] for kind in RETYPED if (old, kind) not in APART]
    # The reference loses the values over a slider when it reads an undo step.
    again = [RELOAD] if old == "slider" else AGAIN
    return INPUTS + column([KINDS[old]] * len(new)) + column(new) + [FLAGS] + again


def copied(before, change):
    """The cells of one column of objects, made ready and copied to the next."""
    return [INPUTS + column(group) + before + [FLAGS, *change] + AGAIN for group in groups(VALUES, 7)]


RIGHT = fill("A1", "A7", "B1", "B7")
USED = column(["y=2x", '"q"', "7", "(5,6)", "=Slider(1,9)", "true", "=n"], "B")
PAIRS = [("1", "2"), ("=n", "=n+1"), ("(1,1)", "(2,2)"), ("=(n,1)", "=(n,2)"), ("=x", "=2x"), ("10°", "20°"),
         ("1", "(1,2)")]


def series(first, second, *before):
    after = [RELOAD] if "x" in first else AGAIN
    return INPUTS + edits(A1=first, A2=second) + list(before) + [FLAGS, fill("A1", "A2", "A3", "A4")] + after


def filled(line, cells, *before):
    return INPUTS + edits(**cells) + list(before) + [FLAGS, command(line), RELOAD]


FILLS = [f"FillCells(D1:D2, {value})" for value in (
    "5", "(1,2)", '"abc"', "y=x", "true", "30°", "x^2", "Segment((0,0),(1,1))", "n+1", "Slider(0,5)", "{5,(1,2)}",
    '{"a","b"}', "{true,30°}", "A1", "{A1}", "{A1,A1}")] + [
    f"FillCells(D1, {value})" for value in ('{"a",(1,2),3}', '{{1,(1,2)},{true,"a"}}', "{A1}")] + [
    f"FillRow(4, {value})" for value in ('{"a",(1,2),3}', "{A1}", "{30°}")] + [
    f"FillColumn(4, {value})" for value in ('{"a",(1,2),3}', "{A1}")]

TEXTS = "4\t(1,2)\t=(1,2)\tabc d\t\"abc\"\n=y=x\t=x^2\ttrue\t=true\t30°"
MIXED = edits(A1="(1,2)", A2="4", A3="y=x", B1="abc d", B2='"abc"', B3="=n+1")
OUTPUTS = ["=Intersect(x^2+y^2=4,y=x)", "=Tangent((3,0),x^2+y^2=4)", "=AngleBisector(y=x,y=2x)"]
TABLE = edits(A1="1", B1="4", A2="2", B2="7")


def create(mode, **options):
    return block("create", "A1", "B2", mode=mode, **options)


def moved(label, *samples):
    return {"action": "trace_move", "object": label, "samples": [list(sample) for sample in samples]}


def traced(line, *samples, copies=False):
    label = line.split(" ")[0]
    copy = [{"action": "trace_option", "object": label, "mode": "copy", "value": True}] if copies else []
    return [command(line), {"action": "trace", "object": label}, *copy, FLAGS, moved(label, *samples),
            UNDO, REDO, RELOAD]


def ordered(line, *before):
    return INPUTS + list(before) + [ORDER, command(line), RELOAD]


TOPICS = {
    # A new cell, with what a file and an undo step keep of it.
    "drawnedit": [INPUTS + [FLAGS] + column(group) + AGAIN for group in groups(VALUES + MORE, 6)],
    "drawnretype": [
        *(over(old) for old in RETYPED),
        INPUTS + edits(A1="0") + [FLAGS] + edits(A1="=Slider(0,5)") + AGAIN,
        INPUTS + edits(A1="(1,2)", A2="0") + toggle("A1", "A2") + [FLAGS] + edits(A1="y=x", A2="(1,2)") + AGAIN,
        INPUTS + edits(A1="(1,2)", B1="=A1") + [FLAGS] + edits(A1="5") + AGAIN,
        INPUTS + edits(A1="5", B1="=A1", C1="=2A1+1") + [FLAGS] + edits(A1="(1,2)") + AGAIN,
        # A number over a point or an inequality is an object of that class.
        *(INPUTS + edits(A1=old) + [FLAGS] + edits(A1=new) + AGAIN for old in MADE_POINTS for new in ("5", "=n+1")),
        *(INPUTS + edits(A1=old, D1="=A1+(1,1)") + [FLAGS] + edits(A1="5") + AGAIN for old in MADE_POINTS[:2]),
        INPUTS + edits(A1=MADE_POINTS[1]) + [FLAGS] + edits(B1="5") + AGAIN,
        INPUTS + edits(A1=MADE_POINTS[0]) + toggle("A1") + [FLAGS] + edits(A1="5") + AGAIN,
        INPUTS + edits(A1=MADE_POINTS[0]) + [FLAGS, paste("5", "A1")] + AGAIN,
        *(INPUTS + edits(A1=old) + [FLAGS] + edits(A1="5", B1="=FormulaText(A1, true, true)", C1="=A1(2)") + AGAIN
          for old in [*INEQUALITIES, "=t>2", "=t^2"]),
        # A reader keeps its lock. The copy of an inequality of x is locked in
        # the reference only (DIFFERENCES.md, "Definitions typed over a used cell").
        *(INPUTS + edits(A1=old, D1="=A1") + [FLAGS] + edits(A1=new) + AGAIN
          for old, new in (("y<x", "5"), ("y<x", "=x^2"), ("=x^2", "=x>2"), ("y=x", "=x^2"))),
        *(INPUTS + edits(A1=old) + [FLAGS, paste("5", "A1")] + AGAIN for old in INEQUALITIES[:2]),
        # A word that the option of the sheet makes a text at once.
        *([EQUALS_REQUIRED] + INPUTS + edits(A1=old) + [FLAGS] + edits(A1="abc") + AGAIN
          for old in ("=(1,2)", "4", "=n+1", '"q"', "=Slider(0,5)")),
        [EQUALS_REQUIRED] + INPUTS + [FLAGS] + edits(A1="abc") + AGAIN,
    ],
    # The fill handle and the clipboard of the sheet: every kind once as it
    # is, once hidden and once shown, over empty and over used cells.
    "drawncopy": [
        *copied([], [RIGHT]),
        *copied(toggle("A1", "A7"), [RIGHT]),
        *copied(USED, [RIGHT]),
        *copied(USED + toggle("A1", "A7"), [RIGHT]),
        *(INPUTS + column(cells) + before + [FLAGS, block("copy", "A1", f"A{len(cells)}"), block("paste", "B1")] + AGAIN
          for cells in (["4", "=n+1", "(1,2)", "true", '"abc"', "abc def"], ["y=x+1", "x^2+y^2=9", "=x^2", "y<x"])
          for before in ([], toggle("A1", "A6"), USED[:6] + toggle("A1", "A6"))),
    ],
    # The object that reads B1 cannot follow the copy: B1 stays with the look
    # of its source.
    "drawnrefused": [
        INPUTS + edits(B1=used, D1=reader, A1="x^2+y^2=9", A2="y=x") + before + [FLAGS, fill("A1", "A2", "B1", "B2"), RELOAD]
        for used, reader in (("4", "=B1+1"), ("=1+3", "=B1+1"), ("(1,2)", "=B1+1"), ("true", "=¬B1"), ("30°", "=B1+1"),
                             ("y=x+1", "=Intersect(B1,y=5)"), ("=n+1", "=B1+1"))
        for before in ([], toggle("A1", "A2"))
    ],
    # The next cells of a series.
    "drawnseries": [
        *(series(*pair) for pair in PAIRS),
        *(series(*pair, *toggle("A2")) for pair in PAIRS),
        *(series(*pair, *edits(A3=used)) for pair in PAIRS[:3] for used in ("7", "(0,0)", "y=x", "=Slider(1,9)")),
        series("(1,1)", "(2,2)", *edits(A3="(0,0)"), *toggle("A3")),
    ],
    "drawnfill": [
        *(filled(line, {"A1": "(1,2)"}) for line in FILLS if "A1" not in line),
        *(filled(line, {"A1": source}, *before("A1"))
          for line in FILLS if "A1" in line for source in ("(1,2)", "4", "y=x", "abc d") for before in (hide, show)
          if source != "y=x" or "{" not in line),
        *(filled(line, {"A1": "(1,2)", "D1": used, "D2": used, "A4": used})
          for line in ("FillCells(D1:D2, A1)", "FillRow(4, {A1})", 'FillRow(4, {"a"})', "FillRow(4, {5})",
                       'FillColumn(4, {5,"a"})', "FillCells(D1, {5})")
          for used in ("7", "(0,0)", "y=x", '"q"', "=Slider(1,9)")),
    ],
    # Text from outside, and a file with a table.
    "drawnpaste": [
        FIRST + [FLAGS, paste(TEXTS, "A1")] + AGAIN,
        *(INPUTS + column([used] * 2) + edits(B1=used, B2=used, C1=used, D1=used, E1=used) + [FLAGS, paste(TEXTS, "A1")]
          + AGAIN for used in ("7", "(0,0)", '"q"', "=Slider(1,9)")),
        INPUTS + MIXED + [FLAGS, block("import", "A1", input="1,2\nabc,3\n", csv=True)] + AGAIN,
    ],
    # The entries Show Object and Show Label of the menu of the sheet.
    "drawnmenu": [
        *(INPUTS + column(group) + [FLAGS, *toggle("A1", "A7"), block("show_label", "A1", "A7")] + AGAIN + toggle("A2", "A3")
          for group in groups(VALUES, 7)),
        INPUTS + MIXED + [FLAGS, *toggle("A1", "B3"), *toggle("A1", "B3"), block("show_label", "B1", "B3")] + AGAIN,
    ],
    # Cells that get other names, are cut or deleted.
    "drawnmove": [
        *(INPUTS + MIXED + before + [FLAGS, block(action, *cells)] + AGAIN
          for before in ([], toggle("A1", "B3"))
          for action, *cells in (("insert_left", "A1"), ("insert_right", "A1"), ("insert_above", "A2"),
                                 ("insert_below", "A1"), ("delete_columns", "A1"), ("delete_rows", "A1"))),
        INPUTS + MIXED + toggle("A1", "B3") + [FLAGS, block("cut", "A1", "B3"), paste("4\t(1,2)", "D1"), UNDO, UNDO],
        INPUTS + MIXED + toggle("A1", "B3") + [FLAGS, block("copy", "A1", "A3"), block("delete", "A1", "A3"),
                                               block("paste", "D1")] + AGAIN,
        INPUTS + MIXED + toggle("A1", "B3") + [FLAGS, block("delete", "A1", "B3")] + edits(
            A1="(1,2)", A2="4", A3="y=x", B1="abc d", B2='"abc"') + AGAIN,
    ],
    # Several outputs of one command.
    "drawnoutputs": [
        *(FIRST + [FLAGS] + edits(A1=source) + AGAIN for source in OUTPUTS),
        *(INPUTS + edits(A1=used) + [FLAGS] + edits(A1=source) + AGAIN
          for used in ("4", "(5,6)") for source in OUTPUTS[1:]),
    ],
    # Objects made elsewhere under the name of a cell, and cells that only an
    # expression names.
    "drawnother": [
        INPUTS + [FLAGS, *(command(line) for line in ("A1 = (1, 2)", "A2 = 4", "A3: y = x", 'A4 = "abc"', "A5 = {1, 2}"))]
        + [fill("A1", "A1", "B1", "B1"), fill("A2", "A2", "B2", "B2"), fill("A3", "A4", "B3", "B4"), RELOAD],
        INPUTS + [FLAGS, command("A1 = (1, 1)"), command("A2 = (2, 2)"), fill("A1", "A2", "A3", "A4"), RELOAD],
        INPUTS + [FLAGS, command("A1 = (1, 2)"), command("A2 = 4"), command('A3 = "abc"')]
        + edits(A1="y=x", A2="(1,2)", A3="abc d") + [RELOAD],
        *(INPUTS + edits(A1="=B1") + [FLAGS] + edits(B1=source) + AGAIN
          for source in ("5", "(1,2)", '"abc"', "abc d", "y=x", "=x^2")),
        *(INPUTS + edits(A1="=B1", C1="=Sum(B1:B3)") + [RELOAD, FLAGS] + edits(B1=source) + AGAIN
          for source in ("5", "(1,2)", '"abc"')),
        INPUTS + edits(C1="=Sum(B1:B3)", C2="=Cell(5,1)") + [FLAGS] + edits(B2="5", E1="5") + AGAIN,
        *(INPUTS + edits(C1="=Length(B1:B3)") + [FLAGS] + edits(B2=source) + AGAIN for source in ("(1,2)", '"abc"', "abc d")),
        *(INPUTS + TABLE + [FLAGS, create(mode)] + AGAIN for mode in ("list", "list_of_points", "matrix", "table_text", "polyline")),
        *(INPUTS + TABLE + [FLAGS, create(mode, by_value=True)] + AGAIN for mode in ("list", "list_of_points", "matrix")),
        INPUTS + TABLE + [FLAGS, block("auto", "A1", "B2", mode="sum")] + AGAIN,
        INPUTS + TABLE + [FLAGS, {"action": "auto_target", "at": "D1", "cell": "A1", "target": "B2", "mode": "mean"}] + AGAIN,
        traced("A = (1, 2)", (2, 3), (4, 5)),
        traced("A = (1, 2)", (2, 3), (4, 5), copies=True),
        traced("m = 1", (2,), (3,)),
        # A list of its own values, and one that reads an object.
        INPUTS + [FLAGS, command("L = {(1, 2), (3, 4)}"), command("M = {(n, 2), (3, 4)}"), RELOAD],
        # An object typed in another case gets the label of the cell.
        *(INPUTS + [command(line), FLAGS] + edits(H9="1", B1="a1") + AGAIN
          for line in ("A1 = (1, 2)", 'A1 = "abc"', "A1 = 4", "A1: y = x")),
    ],
    # The order in which the fills make the cells.
    "drawnorder": [
        *(ordered(line) for line in (
            "FillCells(A1, {1, 2})", "FillCells(A1, {1, 2, 3})", 'FillCells(A1, {"a", (1, 2)})', "FillCells(A1, {{1, 2}, {3, 4}})",
            "FillCells(A1:B2, {1, 2})", "FillCells(A1:A3, n + 1)", "FillRow(1, {1, 2, 3})", "FillColumn(1, {1, 2, 3})")),
        ordered("FillCells(A1, {1, 2, 3})", *edits(B1="7")),
        ordered("FillCells(A1, {1, 2, 3})", *edits(A1="7", C1="8")),
        ordered("FillCells(A1, {1, 2})", *edits(A1="7", D1="=B1")),
        ordered("FillCells(C1, {1, 2})", *edits(A1="7", D1="=A1")),
    ],
}

cases = [
    {
        "id": f"spreadsheet-{topic}-{number:03d}",
        "group": "spreadsheet",
        "script": [],
        "steps": [{"action": "initial"}],
        "spreadsheet": actions,
    }
    for topic, group in TOPICS.items()
    for number, actions in enumerate(group, 1)
]
Path(__file__).with_name("spreadsheet_drawing.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
