#!/usr/bin/env python3
"""Typed cell input of the desktop sheet (MyCellEditorSpreadsheet and
RelativeCopy.prepareAddingValueToTableNoStoringUndoInfo)."""

import json
from pathlib import Path

EQUALS_REQUIRED = {"action": "equals_required"}
RELOAD = {"action": "reload"}
UNDO = {"action": "undo"}


def edit(cell, source):
    return {"action": "edit", "cell": cell, "input": source}


def command(source, *labels):
    return {"action": "command", "input": source, "observe": list(labels)}


def observe(*labels):
    return command("zz = 0", *labels)


def case(topic, *actions):
    return {
        "id": f"spreadsheet-input{topic}-001",
        "group": "spreadsheet",
        "script": [],
        "steps": [{"action": "initial"}],
        "spreadsheet": list(actions),
    }


cases = [
    case("expression", edit("A1", "1+2"), edit("A2", "=1+2"), edit("A3", " 2*3 "),
         observe("A1", "A2", "A3")),
    case("point", edit("A1", "(1, 2)"), edit("A2", "(1,2)+(3,4)"), observe("A1", "A2")),
    case("function", edit("A1", "x^2"), edit("A2", "x"), edit("A3", "y"),
         observe("A1", "A2", "A3")),
    case("words", edit("A1", "word"), edit("A2", "hello world"), edit("A3", "Total:"),
         edit("A4", "abc"), observe("A1", "A2", "A3", "A4")),
    case("command", command("c = Circle((0, 0), 1)"), edit("A1", "Dilate(c, 2)"),
         observe("A1")),
    case("numbers", edit("A1", "-3"), edit("A2", "5%"), edit("A3", "30°"),
         edit("A4", "1E3"), edit("A5", "2.50"), observe("A1", "A2", "A3", "A4", "A5")),
    case("quotes", edit("A1", '"abc"'), edit("A2", '"abc'), edit("A3", 'a"b'),
         edit("A4", '"a"b"'), observe("A1", "A2", "A3", "A4")),
    case("self", edit("A1", "2"), edit("A1", "A1"), edit("B1", "=B1+1"), observe("A1")),
    case("label", command("a = 5"), edit("A1", "a"), edit("A2", "A"),
         command("a = 7", "A1", "A2")),
    case("cellname", edit("A1", "4"), edit("B1", "A1"), edit("B2", "a1"),
         edit("A1", "6"), observe("A1", "B1", "B2")),
    case("undefined", edit("A1", "a+b"), edit("A2", "=q+1"), edit("A3", "Foo(1)"),
         observe("A1", "A2", "A3")),
    case("textfail", edit("A1", "hello"), edit("A1", "=1+"), observe("A1")),
    case("numberfail", edit("A1", "2"), edit("A1", "=1+"), observe("A1")),
    case("childfail", edit("A1", "2"), edit("B1", "=A1+1"), edit("A1", "=1+"),
         edit("A1", "(1, 2)"), edit("A1", "hello"), observe("A1", "B1")),
    case("retype", edit("A1", "2"), edit("A1", "(3, 4)"), edit("A2", "(1, 1)"),
         edit("A2", "5"), edit("A3", "hello"), edit("A3", "7"), observe("A1", "A2", "A3")),
    case("blank", edit("B2", "=A1+1"), edit("A1", "3"), observe("A1", "B2"), RELOAD,
         observe("A1", "B2")),
    case("blankkind", edit("B2", "=A1+1"), edit("C2", "=A3+1"), edit("D2", "=A5*2"),
         edit("A1", "=2+1"), edit("A3", "hello"), edit("A5", "(1, 2)"),
         observe("A1", "A3", "A5", "B2", "C2", "D2")),
    case("blankundo", edit("B2", "=A1+1"), edit("A1", "3"), edit("C1", "1"), UNDO,
         observe("A1", "B2")),
    case("cycle", edit("A1", "=A2+1"), edit("A2", "=A1+1"), observe("A1")),
    case("equalsrequired", EQUALS_REQUIRED, edit("A1", "1+2"), edit("A2", "=1+2"),
         edit("A3", "-4"), edit("A4", '"x"'), edit("A5", "1E3"), edit("A6", "5%"),
         edit("A7", "text"), observe("A1", "A2", "A3", "A4", "A5", "A6", "A7")),
    case("clear", edit("A1", "2"), edit("B1", "=A1+1"), edit("A1", ""),
         observe()),
    case("fillpolygon", edit("A1", "1"), command("FillCells(A1:A3, Polygon((1,1),(2,1/2),4))")),
    case("copypolygon", command("P = (0, 0)"), command("Q = (4, 0)"), command("R = (0, 3)"),
         command("poly1 = Polygon(P, Q, R)", "poly1"),
         command("poly2 = CopyFreeObject(poly1)", "poly1", "poly2"),
         command("SetCoords(Q, 8, 0)", "poly1", "poly2")),
    case("stylecell", command("SetColor(A1, \"red\")", "A1"), edit("B1", "=A1+1"),
         RELOAD, observe("A1", "B1")),
]

Path(__file__).with_name("spreadsheet_input.json").write_text(
    json.dumps({"cases": cases}, indent=2) + "\n", encoding="utf-8"
)
