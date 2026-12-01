"""Writes inputs.json: the cases of ToolbarProbe.

Run `harness.sh toolbars` (in the pinned container) afterwards.
"""

import json
import pathlib

DESKTOP = (
    "0 39 73 62 | 1 501 67 , 5 19 , 72 75 76 | 2 15 45 , 18 65 , 7 37 | 4 3 8 9 , 13 44 , 58 , 47 | "
    "16 51 64 , 70 | 10 34 53 11 , 24  20 22 , 21 23 | 55 56 57 , 12 | 36 46 , 38 49  50 , 71  14  68 | "
    "30 29 54 32 31 33 | 25 17 26 60 52 61 | 40 41 42 , 27 28 35 , 6"
)
OLD = (
    "0 39 59 | 1 501 67 , 5 19 , 72 75 76 | 2 15 45 , 18 65 , 7 37 | 4 3 8 9 , 13 44 , 58 , 47 | "
    "16 51 64 , 70 | 10 34 53 11 , 24 20 22 , 21 23 | 55 56 57 , 12 | 36 46 , 38 49 50 , 71 | "
    "30 29 54 32 31 33 | 17 26 62 73 , 14 68 | 25 52 60 61 | 40 41 42 , 27 28 35 , 6"
)
LEGACY = (
    "0 39 59 || 1001 5 19 | 2 15 45 18 , 7 37 | 4 3 8 9 , 13 44 , 58 , 47 || 16 51 | 10 34 53 11 , "
    "24 20 22 , 21 23 | 55 56 57 , 12 || 36 46 , 38 49 50 | 30 29 54 32 31 33 | 25 52 , 17 26 , 14 || "
    "40 41 42 , 27 28 35 , 6"
)
SHEET = (
    "0 || 2020 , 2021 , 2022 , 66 || 2001 , 2003 , 2002 , 2004 , 2005 || 2040 , 2041 , 2042 , 2044 , 2043"
)

DEFINITIONS = [
    "", " ", "0", "00", "007", "0 1 2", "0,1", "0 , 1 2 | 3 4 5 || 7 8 9", "|", "||", "|||", ",", ", ,",
    "| 0", "0 |", "| 0 |", "0 | | 1", "0|1", "0||1", "0 || 1", "0|||1", "1|,|2", "1 , | , 2", ", 1", "1 ,",
    ",1,2,", "59", "59 | 1", "1 59 2", "1011", "0 1011 | 59 | 1011", "59 , 59", "159", "0 59", "0 39 59",
    "-1", "0 -1 2", "1 - 2", "1.5", "1e3", "a", "0 a 1", "null", "0x10", "1;2", "1\t2", "1\n2", "1 2",
    "١", "1٠2", "١ | ٢", "１", "1\U0001d7cf2",
    "2147483647", "2147483648", "-2147483649", "99999999999", "0 2147483648 1", "000000000000000000001",
    "100000", "100001", "100001 100002", "0 | 100001", "0 || 100001", "0 || 100001 100002", "0 | 1 100001",
    "0 | 10000", "0 | 123456", "0 | 999999 | 5", "0 | 12345a", "0 | 100001|", "|100001", "| 100001",
    "0|100001", "0 | 100001 , 100003", "1000010 | 100001", "0 | 12345678",
    "43", "63", "48", "72", "77", "110", "502 510", "1001 | 1002", "2001 , 2002", "5000", "100000 | 100001",
    "0 0", "0 | 0", "1 1 | 1", "1 2 | 2 1", "[0]", "0 (1 2) 3", "0 | {1 | 2} | 3", "<0>", "0 & 1", "'0'",
    "0 1 2 3 4 5 6 7 8 9 10", " 0  |  1 ", "0 |1", "0| 1", "5 5 9 59 5959 595",
    DESKTOP, OLD, LEGACY, SHEET,
    DESKTOP + " || 100001", DESKTOP + " || 100001 100002 ", DESKTOP + " | 100002 100001",
    DESKTOP.replace(" 72", ""), DESKTOP.replace("0 39", "0 77"), DESKTOP.replace(" | ", " || "),
    DESKTOP.replace(",", ""), DESKTOP.replace(" 6", " 6 "), DESKTOP + " ", " " + DESKTOP,
    DESKTOP.replace("0 39 73 62", "0 73 62"), DESKTOP.replace("25 17 26 60 52 61", "25 60 52 61"),
    "0 | 1 501 5 19 67 | 2 15 45 18 , 7 37 | 514 3 9 , 13 44 , 47 | 16 51 | 551 550 11 , 20 22 21 23 , "
    "55 56 57 , 12 | 69 | 510 511 , 512 513 | 533 531 , 534 532 , 522 523 , 537 536 , 535 , 538 | 521 520 | "
    "36 , 38 49 560 | 571 30 29 570 31 33 | 17 | 540 40 41 42 , 27 28 35 , 6 , 502",
    "0 | 1 501 5 19 , 67 | 2 15 45 18 , 7 37 | 514 3 9 , 13 44 , 47 | 16 51 | 551 550 11 ,  20 22 21 23 , "
    "55 56 57 , 12 | 69 | 510 511 , 512 513 | 533 531 , 534 532 , 522 523 , 537 536 , 535 , 538 | 521 520 | "
    "36 , 38 49 560 | 571 30 29 570 31 33 | 17 | 540 40 41 42 , 27 28 35 , 6 , 502",
    "1001 | 1002 | 1003  || 1005 | 1004 || 1006 | 1007 | 1010 || 1008 1009 || 66 68 || 6",
    "0 | " * 40 + "1", "0 " * 100, ", " * 50 + "1",
]


def tool(shown=True, view=None):
    return {"shown": shown, "view": view}


REFRESHED = [
    {"text": text, "active": active, "tools": tools}
    for text in [
        "", "0", "0 | 1", "0 | 1 |", "0 | 1 ||", "0 | 1 || ", " 0 | 1 ", "0 || 100001", "0 || 100002",
        "0 || 100001 100002", "0 | 1000011", "0 | 100001 , ", "0,1", "0 | 1|2", "a", DESKTOP,
        DESKTOP + " || 100001", "0 | 1  ",
    ]
    for active, tools in [
        (1, []),
        (1, [tool()]),
        (1, [tool(), tool()]),
        (1, [tool(False), tool()]),
        (1, [tool(view=2), tool(view=1), tool()]),
        (-1, [tool()]),
        (4, [tool(), tool(view=4)]),
    ]
]


def gui(inner, version="5.0"):
    return f'<geogebra format="{version}"><gui>{inner}</gui><construction/></geogebra>'


def perspective(inner, name="tmp"):
    return f'<perspectives><perspective id="{name}">{inner}</perspective></perspectives>'


VIEW = (
    '<view id="{id}" {toolbar}visible="true" inframe="false" stylebar="false" location="{way}" '
    'size="300" window="100,100,600,400"/>'
)


def views(*panels):
    out = "".join(
        VIEW.format(id=i, way=way, toolbar="" if bar is None else f'toolbar="{bar}" ')
        for i, way, bar in panels
    )
    return f"<views>{out}</views>"


TWO = [(1, "1", None), (2, "3", None)]
PANES = '<panes><pane location="" divider="0.25" orientation="1"/></panes>'


def items(value):
    return perspective(PANES + views(*TWO) + f'<toolbar show="true" items="{value}" position="1" help="false"/>')


FILES = {
    "none": gui(""),
    "no-gui": '<geogebra format="5.0"><construction/></geogebra>',
    "perspective-only": gui(perspective(PANES + views(*TWO))),
    "items": gui(items("0 | 1 2 , 3 || 4")),
    "items-empty": gui(items("")),
    "items-null": gui(items("null")),
    "items-word": gui(items("tools")),
    "items-unknown": gui(items("0 | 9999 , 4711 | 100001")),
    "items-desktop": gui(items(DESKTOP)),
    "items-macro": gui(items("0 || 100001 100002")),
    "items-overflow": gui(items("0 | 99999999999")),
    "items-missing": gui(perspective(PANES + views(*TWO) + '<toolbar show="true" position="1" help="false"/>')),
    "items-only": gui(perspective(PANES + views(*TWO) + '<toolbar items="0 | 1"/>')),
    "items-hidden": gui(perspective(PANES + views(*TWO) + '<toolbar show="false" items="0 | 1"/>')),
    "items-south": gui(
        perspective(PANES + views(*TWO) + '<toolbar show="true" items="0 | 1" position="5" help="true"/>')
    ),
    "items-no-help": gui(perspective(PANES + views(*TWO) + '<toolbar show="true" items="0 | 1" position="5"/>')),
    "items-bad-position": gui(
        perspective(PANES + views(*TWO) + '<toolbar show="true" items="0 | 1" position="x" help="true"/>')
    ),
    "items-twice": gui(
        perspective(PANES + views(*TWO) + '<toolbar items="0 | 1"/><toolbar items="2 | 3"/>')
    ),
    "str-inside": gui(perspective(PANES + views(*TWO) + '<toolbar str="0 | 1 2"/>')),
    "str-and-items": gui(perspective(PANES + views(*TWO) + '<toolbar str="0 | 1 2" items="3 | 4"/>')),
    "outside-str": gui('<toolbar str="0 | 1 2 , 3"/>', "3.2"),
    "outside-str-new": gui('<toolbar str="0 | 1 2 , 3"/>'),
    "outside-items": gui('<toolbar show="true" items="0 | 1 2" position="1" help="false"/>'),
    "outside-items-old": gui('<toolbar show="true" items="0 | 1 2"/>', "3.2"),
    "outside-before": gui('<toolbar str="0 | 1"/>' + perspective(PANES + views(*TWO))),
    "outside-after": gui(perspective(PANES + views(*TWO)) + '<toolbar str="0 | 1"/>'),
    "outside-after-items": gui(items("5 | 6") + '<toolbar items="0 | 1"/>'),
    "outside-before-items": gui('<toolbar items="0 | 1"/>' + items("5 | 6")),
    "outside-show": gui('<show algebraView="false" spreadsheetView="true"/><toolbar str="0 | 1"/>', "3.2"),
    "two-perspectives": gui(
        "<perspectives>"
        + f'<perspective id="a">{PANES + views(*TWO)}<toolbar items="0 | 1"/></perspective>'
        + f'<perspective id="tmp">{PANES + views(*TWO)}<toolbar items="2 | 3"/></perspective>'
        + f'<perspective id="b">{PANES + views(*TWO)}<toolbar items="4 | 5"/></perspective>'
        + "</perspectives>"
    ),
    "views": gui(
        perspective(
            PANES
            + views((1, "1", None), (2, "3", None), (4, "1,1", SHEET), (8, "1,3", "1001 | 1002"), (512, "1,2", "0 | 1"))
            + '<toolbar items="0 | 1"/>'
        )
    ),
    "views-odd": gui(
        perspective(
            PANES
            + views((1, "1", "0 | 1"), (2, "3", "5"), (4, "1,1", ""), (8, "1,3", "null"), (64, "1,2", "x"))
            + '<toolbar items="0 | 1"/>'
        )
    ),
    "views-no-bar": gui(perspective(PANES + views((1, "1", None), (4, "3", "0 || 2001")))),
}
for number, text in enumerate(
    [
        LEGACY, "1,2", "1|2", "1||2", "1 2", "1  2", "0 | 1001", "999", "1000", "1001 1002", "2000000000",
        "99999999999", "", "null", "a1b2", "1 , 2 | 3", "007", "١", "1١", "0 | 100001", "12|", ",5",
        "| 1 |", "0 59 | 1011",
    ]
):
    quoted = text.replace("&", "&amp;").replace('"', "&quot;")
    FILES[f"str-{number:02}"] = gui(perspective(PANES + views(*TWO) + f'<toolbar str="{quoted}"/>'))

out = {
    "definitions": DEFINITIONS,
    "refreshed": REFRESHED,
    "files": [{"id": f"toolbar-{name}", "xml": xml} for name, xml in FILES.items()],
}
path = pathlib.Path(__file__).with_name("inputs.json")
path.write_text(json.dumps(out, indent=1, ensure_ascii=True) + "\n")
