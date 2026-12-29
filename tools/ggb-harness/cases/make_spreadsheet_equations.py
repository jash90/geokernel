#!/usr/bin/env python3
"""Cells that hold the equation of a line or a conic: typed into the cell,
dragged with the fill handle, filled with FillCells and copied (RelativeCopy,
CmdFillCells, CopyPasteCut), and the products of names that touch
(VariableReplacerAlgorithm, ExpressionNode.fixPowerFactorial)."""

import json
from pathlib import Path

UNDO = {"action": "undo"}
REDO = {"action": "redo"}
RELOAD = {"action": "reload"}


def edits(**cells):
    return [
        {"action": "edit", "cell": cell, "input": source}
        for cell, source in cells.items()
    ]


def command(source, *observe):
    return {"action": "command", "input": source, "observe": list(observe)}


def block(action, first, last=None, **options):
    return {"action": action, "cell": first, "target": last or first, **options}


def fill(first, last, at, at_end):
    return block("fill", first, last, at=at, at_end=at_end)


def drag(cell, target):
    return {"action": "drag", "cell": cell, "target": target}


def observe(*labels):
    """A line that only makes the harness record the objects of the cells.
    An undo after it would take it back here and not in GeoGebra, where only
    an edit stores a step."""
    return command("seen = 0", *labels)


COLUMN = edits(B1="4", B2="9", B3="16")
SHEET = edits(B1="2", C1="3", B2="5", C2="7", B3="11", C3="13") + [command("k = 4")]
CELLS = ("A1", "A2", "A3")
DOWN = fill("A1", "A1", "A2", "A3")
DRAG = drag("A1", "A3")
FILL = command("FillCells(A2:A3, A1)")
COPY = block("copy", "A1")
CUT = block("cut", "A1")
DELETE = block("delete", "A1")
SMALL = edits(B1="2", C1="3", B2="1.5", C2="2.5", B3="0.5", C3="1.25") + [command("k = 4"), command("h(x) = x^2")]
CONIC = "x^2+y^2=B1"
LOSE = block("delete", "B1")

# Products of glued names: the reference reads one variable and takes it apart.
GLUED = [
    "x^2+B1C1y^2=25", "y^2+kB1x^2=25", "x^2+$B$1$C$1y^2=25", "x^2+$B1C$1y^2=25", "x^2+kB$1y^2=25",
    "x^2+B1C1x y+y^2=25", "y^2=kB1x+$C$1", "(x-B1)^2+kC1y^2=B1 C1", "y^2+k $B$1 x^2=25", "y^2+k($B1)x^2=25",
    "x^2+(B1C1y)^2=25", "y=B1C1x", "y=kB1x+C1", "y=$B$1x", "y=$B$1 x",
]
# More of them, only dragged.
GLUED_DRAGS = [
    "x^2+B1C1^2=25y", "x^2+k$B$1y^2=25", "x^2+2$B$1y^2=25", "x^2+2B1C1y^2=25", "x^2+B$1xy+y^2=9", "x^2+B1^2y^2=25",
    "x^2+B1^2C1y^2=25", "x^2+B1x^2y^2=25", "x^2+B1 C1y^2=25", "x^2+(B1)y^2=25", "x^2+kky^2=25", "x^2+kkB1y^2=25",
    "x^2+B1ky^2=25", "x^2+xB1+y^2=9", "x^2+x B1+y^2=9", "x^2+xB1^2+y^2=9", "x^2+B2B1y^2=25", "x^2+B1/C1y^2=25",
    "x^2+sqrt(B1)y^2=25", "x^2-B1C1y^2=25", "x²+B1C1y²=25", "x^2+B1C1y³=25", "x^2+B1C1D1y^2=25", "y=B1D1x",
    "=$B$1$C$1", "=B1C1", "=B1C1^2", "=kB1", "=kB$1", "=k$B$1", "=2B1^2", "=B1x^2", "=B1C1x^2", "=kB1x^2+C1", "=(B1x)^2",
    "=60/B1C1", "=60/B1C1^2", "=C1^B1k", "=B1C1!",
]
# The same names outside the sheet.
VALUES = ["a = 2", "b = 3", "k = 4", "k_1 = 5", "k_2 = 6", "dog = 7", "B1 = 2", "C1 = 3"]
NAMES = [
    "n = a(b)^2", "g(x) = a(x+1)^2", "c: a(x)^2+y^2=4", "n = ab^2", "n = a b^2", "n = ab!", "n = 2ab^2", "n = k_1k_2^2",
    "n = kaa^2", "n = aa^2", "n = abpi^2", "n = api^2", "f(t) = at^2", "f(t) = abt^2", "g(x) = a(x)^2", "n = a(b)!",
    "n = (ab)^2", "g(x) = kbx^2", "g(x) = ax^2 b", "n = kk_1^2", "n = k_1k_1^2", "n = dogb^2", "n = dogb", "g(x) = dogx^2",
    "g(x) = dogxb^2", "n = dog(b)^2", "n = dog^2b", "n = dog2^2", "g(x) = x(x+1)^2", "n = a²b²", "n = dogb²",
    "g(x) = xdog^2", "n = dogdog^2", "n = dogb°", "n = B1C1!", "n = B1C1^2^2", "n = B1C1^-1", "n = -B1C1^2",
    "n = B1C1b^2", "n = C1^2B1", "n = B1C1/B1", "n = 6/B1C1", "n = B1^C1b", "c: ax^2+y^2=4", "c: x^2+aby^2=25",
    "g(x) = abx^2", "g(x) = ax^2", "c: x^2+aay^2=25", "g(x) = abx^2+ax",
]


# A glued name as one operand: behind a sign, a root or a function.
SPLIT = [
    "=e^-kB1", "=2^-B1C1", "=2^-B1C1^2", "=2^-B1C1!", "=2^B1C1^2", "=2^B1C1!", "=60/-B1C1", "=60/+B1C1", "=60/-B1C1^2",
    "=60/--B1C1", "=60/B1C1/C1", "=60/B1C1^kB1", "=60/B1C1 C1", "=60/√B1C1", "=B1C1!^2", "=C1^B1C1^B1", "=C1^2^-B1C1",
    "=2^B1C1^-B1C1^2", "=B1C1/2", "=k B1C1/C1", "=k²B1C1/2", "=B1C1/C1B1", "=k-B1C1/C1", "=k*-B1C1/C1", "=√B1C1",
    "=√B1C1k", "=√B1C1^2", "=√B1C1!", "=2^√B1C1^2", "=2^-√B1C1", "=C1^√B1^2", "=60/B1C1^√B1C1", "=sin B1C1",
    "=sin B1C1^2", "=sin B1C1/2C1", "=sin B1C1 C1", "=C1 sin B1C1", "=sin^2 B1C1", "=sin²B1C1/2", "=sin^2 B1C1!^2",
    "=sin √B1C1^2", "=sin 2B1C1", "=ln B1C1^2/B1C1", "=log_{2} B1C1^2", "=B1C1°", "=60/B1C1°", "=|B1C1|/B1C1", "={B1C1,kB1}",
    "=If(B1C1>3,B1C1,-B1C1)", "x^2+2^-B1C1y^2=9", "x^2+√B1C1y^2=9", "x^2+y^2=k/B1C1", "y=√B1x", "y=B1C1x/2",
    "x^2+B1C1y^2/C1=9", "y=x^2/B1C1",
]
# Functions in names written together (makeSplitCommand, fixPowerFactorialTrig).
FUNCTIONS = [
    "=sinB1", "=sqrtB1", "=lnB1", "=sinB1C1", "=ksinB1", "=B1sinC1", "=cosB1sinC1", "=sin2B1", "=sinB1^2", "=sinB1C1^2",
    "=sinB1!", "=60/sinB1^2", "=e^sinB1", "=2sinB1°", "=60/sinB1°", "=sinB1C1°", "=B1sin(C1)", "=$B$1sin(C1)",
    "=B1sin(C1)^2", "=60/B1sin(C1)", "=2^-B1sin(C1)^2", "=B1sin(C1)/2", "=√B1C1sin(C1)", "=√B1sinC1", "=sin B1sin(C1)",
    "=B1sin C1B1", "=B1sin^2 C1", "=B1sinC1 k", "=B1sinC1 k/C1", "=B1sinC1^2 k", "=B1sinC1(k)", "=B1sinC1(B1)^2",
    "=60/B1sinC1 k", "=2^ksinB1 k", "=√ksinB1 k", "=-ksinB1 k", "=ksincosB1 C1", "=ksinB1 sinC1", "=B1sinC1°",
    "=B1sinC1 B1C1/C1 k", "=ksinB1 60/-B1C1^2", "y=B1C1sin(x)", "y=B1sinx C1", "x^2+B1sin(C1)y^2=25", "x^2+sinB1y^2=9",
    "=sin²(B1)/2", "=sin²(B1C1)/2", "=sin² (B1)/2", "=hB1", "=B1h",
]
# Formulas that the cell editor shows as they are printed once their cells
# have moved.
MOVED = [
    "x^2+B1C1y^2=25", "y=kB1x", "=B1sin(C1)", "=Sum(jB1, j, 1, 3)", "y=$B$1x", "x^2+$B$1$C$1y^2=25", "=60/B1C1^2",
    "=2^B1C1", "=sinB1", "=B1C1/k",
]
INVERSES = ["=sin^-1(B3)", "=asind(B3)", "=asin(B3)", "=asinB3", "=tan^-1 B1", "=atanB1C1", "=cos⁻¹(B3)/2", "=tan^-1 B1C1"]
# The variables of commands are no objects of the construction.
LOCALS = [
    "=Sequence(jB1, j, 1, 3)", "=Sequence(jB1^2, j, 1, 3)", "=Sequence(sinjB1, j, 1, 3)", "=Sequence(2^-jB1, j, 1, 3)",
    "=Sequence(jB1, j, B1C1, 3C1)", "=Sum(jB1, j, 1, 3)", "=Sum(j/B1C1, j, 1, 3)", "=Product(jB1, j, 1, 3)",
    "=Zip(abB1, a, {1, 2}, b, {3, 4})", "=Sequence(Sequence(njB1, n, 1, 2), j, 1, 2)", "=IterationList(aB1, a, {1}, 3)",
    "=Sequence((jB1,jC1), j, 1, 3)", "=Sequence(j_1B1, j_1, 1, 3)", "=Sum(Sequence(jB1, j, 1, 3))B1C1",
]
SPLIT_NAMES = [
    "n = 2^ab^2", "n = 2^ab!", "n = 2^-ab^2", "n = 2^ab^2^2", "n = 2^ab²", "n = 2^a(b)^2", "n = 2^-a(b)^2", "n = √ab",
    "n = √abk", "n = √ab^2", "n = √ab!", "n = 2^√ab", "n = √a(b)", "n = √a(b)b", "n = √(ab)", "n = 2/√ab", "n = √kaa^2",
    "n = √ab°", "g(x) = e^ax^2", "g(x) = 2^xx^2", "g(x) = 2^x(x+1)^2", "g(x) = √ax", "g(x) = √axx", "g(x) = √x(x+1)",
    "g(t) = t(t+1)^2", "g(t) = 2^t(t+1)", "c: √ax^2+y^2=4", "c: x^2+2^ab^2y^2=9000", "n = sinb^2", "n = sinab^2",
    "n = sin2b^2", "n = sinb!", "n = sincosb^2", "n = 2^sinb^2", "n = sinb°", "n = 60/sinb°", "n = sinkb°", "n = sinbdeg",
    "n = dogsinb", "n = asinb", "n = atanb", "n = b2", "n = b2^2", "n = ab2k", "n = b2.5", "n = √b2", "n = 1/b2",
    "n = ln2", "n = ln2b", "n = log_{2} b^2", "n = log_{2} ab^2/k", "n = asin0.5", "n = kPIb", "n = kpib^2", "n = e2", "n = 1e3", "n = 1e3^2", "g(x) = 3x2",
    "g(x) = sinx2", "c: b2x^2+y^2=25", "c: x2+y2=4", "n = bsin(a)^2", "n = 2^bsin(a)", "n = √bsin(a)", "n = bsin^2(a)",
    "n = bsin a^2", "n = basin(0.5)", "n = 60/dogsin(b)", "n = dogsin(b)a", "g(x) = axsin(x)", "g(x) = xsin(x)^2",
    "c: x^2+bsin(a)y^2=25", "n = dogsinb a", "n = dogsinb a k", "n = dogsinb^2 a", "n = dogsinb! a", "n = 2/dogsinb a",
    "n = dogsinb(a)k", "n = dogsincosb a", "n = dogsincos(b)", "n = dogsinb*a", "n = sinb a", "n = sindogcosb°",
    "n = dogsinb°", "g(x) = xsinx cosx", "g(x) = sinxcosx", "g(x) = xlnx - x", "n = sin²(b)/2", "n = 1/a²(b)",
    "n = a²(b)^2", "g(x) = sin²(x)/2", "g(x) = 1/x²(x+1)", "p = Polygon((0,0), (4,0), 1e3)",
]


def name(line):
    return line.replace(":", " ").replace("(", " ").split()[0]


def element(label, kind, source, inner=""):
    return (f'<expression label="{label}" exp="{source}"/><element type="{kind}" label="{label}">'
            f'<show object="true" label="false"/>{inner}</element>')


def opened(kind, source, lock=None):
    """A file with a number and a cell with an equation, locked or not."""
    tag = "" if lock is None else f'<fixed val="{str(lock).lower()}"/>'
    number = element("B1", "numeric", "4", '<value val="4"/>')
    return {"action": "load", "input":
            '<geogebra format="5.0"><spreadsheetView><spreadsheetColumn id="0" width="70"/><layout showGrid="true"/>'
            f'</spreadsheetView><construction>{number}{element("A1", kind, source, tag)}</construction></geogebra>'}


def deleted(first, second):
    """A2 reads A1, which goes before A2 is pasted."""
    return COLUMN + edits(A1=first, A2=second) + [
        block("copy", "A2"), block("delete", "A1", "A2"), block("paste", "C1")]


TOPICS = {
    "splitcells": [SMALL + edits(A1=formula) + [DRAG, observe(*CELLS)] for formula in SPLIT],
    "splitfunctions": [SMALL + edits(A1=formula) + [DRAG, observe(*CELLS)] for formula in FUNCTIONS],
    "splitinverse": [SMALL + edits(A1=formula) + [DRAG, observe(*CELLS)] for formula in INVERSES],
    "splitlocals": [SMALL + edits(A1=formula) + [DRAG, observe(*CELLS)] for formula in LOCALS],
    "splitnames": [[command(value) for value in VALUES] + [command(line, name(line))] for line in SPLIT_NAMES],
    # A row or a column comes or goes: every object keeps the cells it reads,
    # also when another number arrives at the old place.
    "gluedmove": [
        *(SMALL + edits(A1=formula) + [block("insert_above", "A1"), UNDO, REDO, RELOAD, observe("A2")]
          for formula in MOVED[:4]),
        *(SMALL + edits(A1=formula) + [block("insert_above", "A1"), RELOAD, observe("A2")] for formula in MOVED[4:]),
        *(SMALL + edits(A1=formula) + [block("insert_left", "A1"), observe("B1"), command("SetValue(C1, 1)")]
          for formula in MOVED[:3]),
        *(SMALL + edits(A3=formula.replace("1", "3")) + [block(action, "A2"), observe(cell), command(f"SetValue({number}, 1)")]
          for formula in MOVED for action, cell, number in (("insert_above", "A4", "B4"), ("delete_rows", "A2", "B2"))),
        *(SMALL + [command(line)] + edits(E9="1") + [block("insert_above", "A2"), UNDO, REDO, RELOAD, observe(name(line))]
          for line in ("c: x^2+B3C3y^2=25", "f(x) = B3x", "f(u) = uB3", "n = B3sin(C3)", "s = Sequence(jB3, j, 1, 3)",
                       "P = (B3C3, kB3)")),
        SMALL + edits(A3="x^2+B3C3y^2=25") + [block("delete_rows", "A1")],
    ],
    # The reader of a file unlocks every curve before it reads the tags.
    "filelock": [
        actions
        for kind, source in (("conic", "x² + y² = B1"), ("line", "y = B1 x"), ("function", "A1(x) = B1 x³"),
                             ("implicitpoly", "x³ + y³ = B1"))
        for actions in (
            [opened(kind, source), DELETE],
            [opened(kind, source, True), DELETE],
            [opened(kind, source, False), DELETE],
            [opened(kind, source), *edits(A1="")],
            [opened(kind, source), LOSE],
            *([[opened(kind, source, True), LOSE]] if kind != "implicitpoly" else []),
            [opened(kind, source), RELOAD, DELETE],
            [opened(kind, source), *edits(B2="1", B3="2"), DOWN, block("delete", "A2", "A3")],
            [opened(kind, source, True), *edits(B2="1", B3="2"), DOWN, block("delete", "A2", "A3")],
        )
    ] + [
        [opened("conic", "x² + y² = B1"), CUT, block("paste", "A3")],
        [opened("conic", "x² + y² = B1"), *edits(A1="x^2+y^2=9"), DELETE],
        [opened("conic", "x² + y² = B1", True), *edits(A1="x^2+y^2=9"), DELETE],
        [opened("conic", "x² + y² = B1"), DELETE, *edits(A1=CONIC), DELETE],
        [opened("conic", "x² + y² = B1"), *edits(B3="2"), COPY, block("paste", "A3"), block("delete", "A3")],
        [opened("conic", "x² + y² = B1"), *edits(B3="2"), COPY, DELETE, block("paste", "A3"), block("delete", "A3")],
        [opened("conic", "x² + y² = B1"), *edits(B2="2"), FILL, block("delete", "A2", "A3")],
        [opened("conic", "x² + y² = B1", True), *edits(B2="2"), FILL, block("delete", "A2", "A3")],
    ],
    # A definition typed over another one takes its lock.
    "equationlock": [
        *(COLUMN + edits(A1=value) + edits(A1=equation) + [DELETE]
          for value in ("2", "abc", "=(1,2)", "=B1+1", "=x^2", "y=x")
          for equation in (CONIC, "y=B1x", "y=x^3")),
        *(COLUMN + edits(A1=CONIC) + edits(A1=value) + [DELETE]
          for value in ("5", "abc", "=(1,2)", "=B1+1", "={1,2}", "=true", '="a"+B1', "=Circle((0,0),1)", "=x^2")),
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [UNDO, REDO, DELETE],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [RELOAD, DELETE],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + edits(B1=""),
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [CUT, block("paste", "A3")],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [DOWN, block("delete", "A2", "A3")],
        COLUMN + edits(A2="7", A1=CONIC) + [DOWN, block("delete", "A2", "A3")],
        COLUMN + edits(A2="7", A1=CONIC) + [FILL, block("delete", "A2", "A3")],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [FILL, block("delete", "A2", "A3")],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [block("insert_above", "A1"), block("delete", "A2")],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + edits(A1="y=x") + [DELETE],
        COLUMN + edits(A1="2") + edits(A1="") + edits(A1=CONIC) + [DELETE],
        COLUMN + edits(A1="2") + [block("paste", "A1", input="=x^2+y^2=B1"), DELETE],
        COLUMN + edits(A1="5") + [{"action": "fix", "cell": "A1"}, DOWN, block("delete", "A2", "A3")],
    ],
    # Another line keeps the form of the equation, and so does another conic.
    "equationform": [
        COLUMN + edits(A1=value) + edits(A1=equation)
        for value in ("=Circle((0,0),1)", "=Line((0,0),(1,2))", "y=x", "x^2+y^2=1")
        for equation in ("(x-1)^2+y^2=9", "x^2+2x+y^2=3", "y=3x", "y=B1x", "x+y=3")
    ],
    # A divisor and a dividend with a sign print in brackets.
    "equationsign": [
        SMALL + edits(A1=formula) + [DRAG]
        for formula in (
            "=x/-B1", "=-B1/x", "=-B1C1/x", "=x/-B1C1", "=1/-x", "=-x/B1", "=x/-(B1+x)", "=x/(-x C1)", "=x/-B1C1^2",
            "=x-1/-B1C1", "x^2+y^2/-B1C1=25", "x^2-B1C1y^2/3=25", "x^2+-B1y^2/C1=25", "y=x/-B1C1", "y=-B1C1x/2",
        )
    ],
    # typed into a cell, over nothing, a number and an equation
    "equationedit": [
        COLUMN + edits(A1=CONIC) + [observe("A1"), command("SetValue(B1, 25)")],
        COLUMN + edits(A1="=" + CONIC) + [observe("A1"), RELOAD],
        COLUMN + edits(A1="2") + edits(A1=CONIC) + [DOWN, UNDO, UNDO],
        COLUMN + edits(A1=CONIC) + edits(A1=CONIC) + [observe("A1"), DOWN],
        COLUMN + edits(A1=CONIC) + edits(A1="x^2+y^2=B2") + [UNDO, REDO, observe("A1"), command("SetValue(B1, 1)")],
        COLUMN + edits(A1=CONIC) + edits(A1="y=B1x") + [observe("A1"), DOWN],
        COLUMN + edits(A1=CONIC) + edits(A1="B1+1") + [DOWN],
        COLUMN + edits(A1="y=B1x") + [observe("A1"), DOWN, RELOAD],
        COLUMN + edits(A1="y=B1 x") + edits(A1="y=B2 x+B3") + [observe("A1")],
        COLUMN + edits(A1="x=B1") + [observe("A1"), DOWN],
        COLUMN + edits(A1="2x+B1y=3") + [observe("A1"), DOWN],
        COLUMN + edits(A1="x^2+y^2=9") + [observe("A1"), DOWN],
        COLUMN + edits(A1="x^2+y^2=B7") + [command("SetValue(B7, 5)"), observe("A1")],
        COLUMN + edits(A1="x^2+y^2=A1"),
        COLUMN + edits(A1="y=A1x"),
        COLUMN + edits(A1="3") + edits(A1="x^2+y^2=A1"),
        COLUMN + edits(A1="3") + edits(A1="y=A1x"),
        COLUMN + edits(A1='"x^2+y^2=B1"') + [DOWN],
        COLUMN + edits(A1="B1x^2+4y^2=36") + [observe("A1"), DOWN],
        COLUMN + edits(A1="x^2") + edits(A1=CONIC) + [observe("A1")],
        COLUMN + edits(A1="abc") + edits(A1=CONIC) + [observe("A1")],
        # A reader that cannot follow keeps the old definition.
        COLUMN + edits(A1="2", C1="=A1+1") + edits(A1=CONIC) + [UNDO],
        COLUMN + edits(A1=CONIC, C1="=Center(A1)") + edits(A1="y=x"),
        COLUMN + edits(A1=CONIC, C1="=Center(A1)") + edits(A1="x^2+y^2=B2 x"),
        COLUMN + edits(A1="x^2+y^2=C5") + edits(A1=CONIC),
        COLUMN + edits(A1="2", C1="=A1+1") + [block("paste", "A1", input="=x^2+y^2=B1")],
    ],
    # other curves of an equation
    "equationother": [
        COLUMN + edits(A1="y=x^2") + [DRAG],
        COLUMN + edits(A1="y=B1x^2") + [DRAG],
        COLUMN + edits(A1="y=B1 x^2+x") + [DRAG],
        COLUMN + edits(A1="y=x^3") + [DRAG],
        COLUMN + edits(A1="y=B1x^3") + [DRAG],
        COLUMN + edits(A1="y=B1 sin(x)") + [DRAG],
        edits(A1="y=x^3", A2="y=2x^3") + [fill("A1", "A2", "A3", "A4")],
        COLUMN + edits(A1="x^3+y^3=B1") + [DRAG],
        COLUMN + edits(A1="x y=B1") + [observe("A1"), DOWN],
        COLUMN + edits(A1="y=B1") + [DOWN],
        COLUMN + edits(A1="c: x^2+y^2=B1") + [DRAG],
        COLUMN + edits(A1="(x-B1)(y-B2)=0") + [observe("A1"), DOWN],
        COLUMN + edits(A1="x^2+y^2<B1") + [DOWN],
        COLUMN + edits(A1="y<B1 x") + [DOWN],
        COLUMN + edits(A1="=Circle((0,0),B1)") + [observe("A1"), DOWN],
        COLUMN + edits(A1="=Line((0,0),(1,B1))") + [observe("A1"), DOWN],
        edits(B1="4", B2="0", B3="16", A1="B1 x^2+y^2=4") + [DOWN],
        edits(B1="4", B2="0", B3="16", A1="B1 x+y=4") + [DOWN],
        COLUMN + edits(A1="y=x^3") + [RELOAD, DRAG],
        COLUMN + edits(A1="=B1x^2") + [RELOAD, DRAG],
    ],
    # the fill handle
    "equationfill": [
        COLUMN + edits(A1=CONIC) + [DOWN, observe(*CELLS), command("SetValue(B2, 25)"), RELOAD],
        COLUMN + edits(A1=CONIC) + [DOWN, UNDO, REDO],
        COLUMN + edits(A1=CONIC) + [DRAG, observe(*CELLS)],
        COLUMN + edits(A1="y=B1 x") + [DOWN, observe(*CELLS), command("SetValue(B2, 25)"), RELOAD],
        COLUMN + edits(A1="y=B1 x") + [DRAG, observe(*CELLS)],
        edits(A2="4", B2="9", C2="16", A1="x^2+y^2=A2") + [fill("A1", "A1", "B1", "C1"), observe("A1", "B1", "C1")],
        edits(B1="4", C1="1", B2="9", C2="2", D1="3", D2="7", A1="x^2+y^2=$B$1+C$1+$D1")
        + [fill("A1", "A1", "A2", "A2"), fill("A2", "A2", "B2", "B2"), observe("A1", "A2")],
        COLUMN + edits(A3="x^2+y^2=B3") + [fill("A3", "A3", "A1", "A2"), observe(*CELLS)],
        # Nothing moves into the first column or above the first row.
        edits(A1="3", B1="4", C2=CONIC) + [fill("C2", "C2", "A2", "B2"), observe("A2", "B2", "C2")],
        edits(A1="3", B1="4", A3=CONIC) + [fill("A3", "A3", "A1", "A2"), observe("A2", "A3")],
        edits(B1="4", C2="=B1*2") + [fill("C2", "C2", "A2", "B2")],
        edits(B1="4", B2="6", C3="=B2*2") + [fill("C3", "C3", "C1", "C2")],
        edits(B1="4", C1="5", E2="=C1*2") + [fill("E2", "E2", "A2", "D2")],
        # A free number that the copy reads takes the value.
        edits(B1="4", C1="=B1*2") + [fill("C1", "C1", "A1", "B1")],
        # An empty cell behind a reference, and a free conic and line.
        edits(B1="4", A1=CONIC) + [DOWN, *edits(B2="1"), observe("A1", "A2"), *edits(B3="2"), RELOAD],
        edits(A1="x^2+y^2=4") + [DOWN, observe(*CELLS)],
        edits(A1="y=2x+1") + [DOWN, observe(*CELLS)],
        COLUMN + edits(A2="7", A3="=A2+1", A1=CONIC) + [DOWN, UNDO, REDO, observe(*CELLS)],
        COLUMN + edits(A1=CONIC, A2="y=B1 x") + [fill("A1", "A2", "A3", "A4")],
        COLUMN + [command("A1: x^2+y^2=B1", "A1"), DOWN, observe(*CELLS)],
        COLUMN + [command("A1: y=B1 x", "A1"), DOWN, observe(*CELLS)],
        COLUMN + edits(A1="x^2+y^2=1/3 B1") + [DOWN, observe(*CELLS)],
        # The readers of a used cell read what it becomes.
        COLUMN + edits(A2="7", C1="=A2+1", A1="=x^2") + [DOWN],
        # When one cannot, the used cells stay and only the new ones are made,
        # without a step of undo.
        COLUMN + edits(A2="7", C1="=A2+1", A1=CONIC) + [DOWN, UNDO],
        COLUMN + edits(A3="7", C1="=A3+1", A1=CONIC) + [DOWN],
        COLUMN + edits(A2="=B2", C1="=A2+1", A1=CONIC) + [DOWN],
        COLUMN + edits(A2="7", C1="=A2+1", A1=CONIC) + [COPY, block("paste", "A2", "A3"), UNDO],
    ],
    "equationglued": [
        actions
        for equation in GLUED
        for actions in (
            SHEET + edits(A1=equation) + [DRAG, observe(*CELLS), command("SetValue(B2, 25)"), RELOAD],
            SHEET + edits(A1=equation) + [FILL, observe(*CELLS)],
        )
    ],
    "gluedcells": [SHEET + edits(A1=formula) + [DRAG] for formula in GLUED_DRAGS],
    "gluednames": [[command(value) for value in VALUES] + [command(line, name(line))] for line in NAMES],
    "equationfillcells": [
        COLUMN + edits(A1=CONIC) + [FILL, observe(*CELLS), command("SetValue(B2, 25)"), RELOAD],
        COLUMN + edits(A1="y=B1 x") + [FILL, observe(*CELLS), command("SetValue(B2, 25)"), RELOAD],
        COLUMN + [command("FillCells(A2:A3, x^2+y^2=B1)"), observe("A2", "A3")],
        COLUMN + [command("FillCells(A2:A3, y=B1 x)"), observe("A2", "A3")],
        edits(B1="4", A1=CONIC) + [FILL, *edits(B2="1"), observe(*CELLS), RELOAD],
        COLUMN + edits(C1="5", C2="6", A1=CONIC) + [command("FillCells(D1:E2, A1)"), observe("D1", "E1", "D2", "E2")],
        edits(A1="x^2+y^2=4") + [FILL, observe(*CELLS)],
        COLUMN + [command("c: x^2+y^2=B1", "c"), command("FillCells(A2:A3, c)"), observe("A2", "A3")],
        COLUMN + [command("c = Circle((0,0), B1)", "c"), command("FillCells(A2:A3, c)"), observe("A2", "A3")],
        COLUMN + edits(A1="y=x^3") + [FILL],
        COLUMN + edits(A1="x^3+y^3=B1") + [FILL],
        COLUMN + edits(A2="7", D1="=A2+1", A1=CONIC) + [FILL, observe(*CELLS)],
    ],
    # An equation is fixed: it survives an empty input and Delete, and the
    # cells it reads only lose their value.
    "heldcells": [
        COLUMN + edits(A1=CONIC) + edits(A1=""),
        COLUMN + edits(A1="y=B1 x") + edits(B1=""),
        COLUMN + edits(A1="=x^2+B1") + [block("delete", "A1", "B1")],
        COLUMN + edits(A1=CONIC) + [LOSE, UNDO, REDO],
        COLUMN + [command("SetValue(B1, 6)")] + edits(A1=CONIC) + [LOSE, UNDO, REDO],
        COLUMN + edits(A1=CONIC) + [LOSE, RELOAD],
        COLUMN + [command("SetValue(B1, 6)")] + edits(A1=CONIC) + [LOSE, RELOAD],
        COLUMN + edits(C1="=B1+1", A1="x^2+y^2=C1") + [block("delete", "C1"), UNDO, REDO],
        COLUMN + edits(C1="=B1+1", A1="x^2+y^2=C1") + [block("delete", "C1"), command("SetValue(B1, 6)")],
        COLUMN + edits(C1="=B1+1", A1="x^2+y^2=C1") + [LOSE, RELOAD],
        COLUMN + edits(A1=CONIC) + [LOSE, *edits(B1="5")],
        COLUMN + edits(A1=CONIC) + [LOSE, *edits(D1="5"), UNDO, REDO],
        edits(B1="(1,2)", A1="y=x(B1) x") + [LOSE, UNDO, REDO],
        edits(B1="(1,2)", A1="y=x(B1) x") + [LOSE, RELOAD],
        COLUMN + edits(A1=CONIC) + edits(B1="") + [UNDO, REDO],
    ],
    # the clipboard
    "equationcopy": [
        COLUMN + edits(A1=CONIC) + [COPY, block("paste", "A3"), observe("A1", "A3")],
        COLUMN + edits(A1=CONIC) + [COPY, DELETE, block("paste", "A3"), observe("A3")],
        COLUMN + edits(A1="y=B1 x") + [COPY, DELETE, block("paste", "A3"), observe("A3")],
        COLUMN + edits(A1=CONIC) + [CUT, block("paste", "A3"), UNDO, UNDO],
        COLUMN + edits(A1="y=B1 x") + [CUT, block("paste", "A3")],
        COLUMN + edits(A1="x^2+y^2=4", A2="y=2x+1")
        + [block("copy", "A1", "A2"), block("delete", "A1", "A2"), block("paste", "C1"), observe("C1", "C2")],
        COLUMN + edits(A1=CONIC) + [block("copy", "A1", "B1"), block("delete", "A1", "B1"), block("paste", "A3")],
        COLUMN + edits(A1=CONIC) + [COPY, *edits(A1="7"), block("paste", "A3")],
        COLUMN + edits(A1=CONIC) + [COPY, *edits(A1="y=x"), block("paste", "C1")],
        COLUMN + edits(A1="y=x") + [COPY, *edits(A1=CONIC), block("paste", "A2")],
        COLUMN + edits(A1="y=x") + [COPY, *edits(A1="y=2x"), block("paste", "A2")],
        COLUMN + edits(A1="x^2+y^2=4") + [COPY, *edits(A1="x^2+y^2=9"), block("paste", "C1")],
        COLUMN + [block("paste", "A1", input="=x^2+y^2=B1"), observe("A1"), DOWN],
        COLUMN + [block("paste", "A1", input="x^2+y^2=B1")],
        COLUMN + edits(A1=CONIC) + [block("insert_above", "A1"), observe("A2"), command("SetValue(B2, 1)")],
        COLUMN + edits(A1=CONIC) + [block("insert_left", "A1"), UNDO, REDO],
        COLUMN + edits(A3="y=B3 x+B1") + [block("delete_rows", "A2"), observe("A2")],
        COLUMN + edits(A3="y=B3 x+B1") + [block("delete_rows", "A1")],
        COLUMN + edits(A1=CONIC) + [COPY, block("paste", "A2", "A3"), UNDO, REDO],
        COLUMN + edits(C2=CONIC) + [block("copy", "C2"), block("paste", "B1")],
    ],
    # A cell that is gone or defined anew is pasted with its definition.
    "deletedcopy": [
        COLUMN + edits(A1="=B1+1") + [COPY, DELETE, block("paste", "A3"), UNDO],
        COLUMN + edits(A1="=$B$1+1") + [COPY, DELETE, block("paste", "A3"), block("paste", "A2")],
        COLUMN + edits(A1="=B1+1") + [CUT, block("paste", "A3")],
        COLUMN + edits(A1="=B1+1") + [block("copy", "A1", "B1"), block("delete", "A1", "B1"), block("paste", "C1")],
        COLUMN + edits(A1="=B1+1") + [block("copy", "A1", "B1"), block("delete", "A1", "B1"), block("paste", "A3")],
        COLUMN + edits(A1="=B1+B2") + [block("copy", "A1", "B1"), block("delete", "A1", "B1"), block("paste", "C1")],
        COLUMN + edits(A1="=B1+1") + [COPY, *edits(A1="7"), block("paste", "A3")],
        COLUMN + edits(A1="=B1+1") + [COPY, *edits(A1="=B2*2"), block("paste", "C1")],
        COLUMN + edits(A1="3") + [COPY, *edits(A1="=B2*2"), block("paste", "C1")],
        COLUMN + edits(A1="3") + [COPY, *edits(A1="abc"), block("paste", "C1")],
        COLUMN + edits(A1='="t" + B2', A2="abc", A3="={B1,3}")
        + [block("copy", "A1", "A3"), block("delete", "A1", "A3"), block("paste", "C1")],
        COLUMN + edits(A1="=B1+1") + [COPY, DELETE, *edits(B3="1"), UNDO, block("paste", "A3")],
        COLUMN + edits(A1="=B1+1") + [COPY, command("SetValue(B1, 7)"), DELETE, block("paste", "C1")],
        COLUMN + edits(A1="=B1+1") + [COPY, DELETE, block("paste", "A1"), block("paste", "B2")],
        COLUMN + edits(A1="=B1+1", C1="=A1*2") + [block("copy", "A1", "C1"), DELETE, block("paste", "A3")],
        COLUMN + [command("k = 4")] + edits(A1="=k B1") + [COPY, DELETE, block("paste", "C1")],
        COLUMN + [command("k = 4")] + edits(A1="=k B1") + [COPY, DELETE, command("Delete(k)"), block("paste", "A2")],
        COLUMN + edits(A1="=Sum(B1:B2)") + [COPY, DELETE, block("paste", "A2")],
        COLUMN + edits(A1="=Sum(B1:B2)") + [COPY, DELETE, block("delete", "B1"), block("paste", "A2")],
        # What a deleted cell stands for goes into the formula as it is.
        *(deleted("=B1+1", formula) for formula in (
            "=A1*2", "=2A1", "=A1^2", "=-A1", "=10-A1", "=10/A1", "=A1 B1", "=sqrt(A1)", "=A1+B2", '="t"+A1',
            "=Sum({A1,B1})", "=$A$1+1", "=If(A1>2,1,0)", "=A1B1")),
        *(deleted(first, second) for first, second in (
            ("-3", "=A1^2"), ("-3", "=10-A1"), ("=(1,2)", "=A1+(1,1)"), ("=(B1,2)", "=x(A1)"), ("={1,2}", "=Sum(A1)"),
            ("abc", '=A1+"x"'), ("0.1", "=A1+B1"), ("45°", "=A1*2"), ("=1/3", "=A1*3"), ("=2+3", "=A1*2"))),
        COLUMN + edits(A1="=B1+1", A2="=A1+B1")
        + [block("copy", "A1", "A2"), block("delete", "A1", "A2"), block("paste", "A3")],
        COLUMN + edits(A1="=B1+1", A2="=A1+B1")
        + [block("copy", "A2"), block("delete", "A1", "A2"), block("paste", "A3")],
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
Path(__file__).with_name("spreadsheet_equations.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
