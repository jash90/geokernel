"""Write the construction protocol replays.

Each case builds a construction line by line and moves through its steps.
The recorder notes the rows, their order and the step after every action.
"""

import json
from pathlib import Path


def line(text):
    return {"do": "exec", "line": text}


def lines(*texts):
    return [line(text) for text in texts]


def do(kind, **fields):
    return {"do": kind, **fields}


def point(label, on=True):
    return do("breakpoint", label=label, on=on)


TRIANGLE = lines("A=(0,0)", "B=(4,0)", "C=(1,3)", "f=Line(A,B)", "g=Line(B,C)")
CIRCLES = lines("A=(0,0)", "B=(4,0)", "c=Circle(A,3)", "d=Circle(B,3)")

CASES = {
    "plain": TRIANGLE,
    "intersections": CIRCLES + lines("C=Intersect(c,d)", "P=(1,1)", "f=Tangent((9,9),c)"),
    "polygon": lines("A=(0,0)", "B=(4,0)", "C=(1,3)", "t=Polygon(A,B,C)", "D=Midpoint(A,B)"),
    "regular": lines("A=(0,0)", "B=(4,0)", "p=Polygon(A,B,5)", "s=Segment(A,B)"),
    "ellipse-axes": lines("A=(0,0)", "B=(4,0)", "C=(1,3)", "e=Ellipse(A,B,C)", "f=Axes(e)", "h=Asymptote(x^2-y^2=1)"),
    "numbers": lines("a=2", "b=a+1", "h(x)=a x", "q=h(b)", 'm="text"', "n={1,2,a}"),
    "unnamed-inputs": lines("Segment((0,0),(1,1))", "Midpoint((2,2),(4,4))"),
    "nested": lines("A=(0,0)", "B=(4,0)", "M=Midpoint(Midpoint(A,B),B)", "k=Circle(Midpoint(A,B),2)"),
    "redefine-free": TRIANGLE + lines("B=(5,1)", "B=A+(1,1)"),
    "redefine-childless": TRIANGLE + lines("h=Line(A,C)", "f=Segment(A,B)"),
    "redefine-parent": TRIANGLE + lines("D=(2,2)", "B=Midpoint(A,D)", "B=(3,3)"),
    "redefine-later-input": TRIANGLE + lines("D=(2,2)", "f=Line(A,D)", "A=D+(1,0)"),
    "redefine-middle": lines("A=(0,0)", "B=(4,0)", "s=Segment(A,B)", "M=Midpoint(s)",
                             "c=Circle(A,M)", "s=Segment(B,A)", "M=Midpoint(A,B)"),
    "redefine-expressions": lines("a=1", "b=2", "c=a+1", "d=b+c", "c=b+3", "e=5", "a=e+1", "d=a+e", "b=d",
                                  "A=(1,1)", "B=A+(1,1)", "C=(a,b)", "B=C+A", "A=2C"),
    "create-mid": TRIANGLE + [do("step", to=1), line("D=(7,7)"), line("e=Line(A,D)"),
                              line("x1=Line(A,C)"), do("last"), line("F=(8,8)"),
                              do("undo"), do("redo"), do("delete", label="D")],
    "create-first": TRIANGLE + [do("step", to=-1), line("D=(7,7)"), do("next"), line("E=(8,8)"),
                                do("undo"), do("undo"), do("redo")],
    "delete-at-step": TRIANGLE + [do("step", to=3), do("delete", label="C"), do("previous"),
                                  do("delete", label="A")],
    "navigate": TRIANGLE + [do("first"), do("previous"), do("previous"), do("next"), do("next"),
                            do("next"), do("last"), do("next"), do("row", to=2), do("row", to=-1)],
    "navigate-outputs": CIRCLES + [line("C=Intersect(c,d)"), do("previous"), do("next"), do("previous"),
                                   do("previous"), do("step", to=99), do("step", to=-2), do("first")],
    "empty": [do("first"), do("next"), do("previous"), do("last")],
    "breakpoints": TRIANGLE + [point("B"), point("f"), do("only_breakpoints", on=True), do("first"),
                               do("next"), do("next"), do("next"), do("previous"), do("previous"),
                               do("previous"), do("last"), do("only_breakpoints", on=False),
                               do("first"), do("last")],
    "breakpoint-outputs": CIRCLES + [line("C=Intersect(c,d)"), line("G=(1,1)"), point("B"),
                                     do("only_breakpoints", on=True), do("first"), do("next"),
                                     do("last"), do("previous"), do("previous")],
    "no-breakpoints": TRIANGLE + [do("only_breakpoints", on=True), do("first"), do("next"),
                                  do("last"), do("previous")],
    "breakpoint-undo": TRIANGLE + [point("B"), line("h=Line(A,C)"), do("undo"), do("redo")],
    "move": TRIANGLE + [do("move", label="C", to=0), do("move", label="f", to=4),
                        do("move", label="g", to=0), do("move", label="A", to=2),
                        do("move", label="A", to=1), do("undo"), do("redo")],
    "move-step": TRIANGLE + [do("step", to=2), do("move", label="C", to=0),
                             do("move", label="C", to=2), do("move", label="A", to=2)],
    "move-outputs": CIRCLES + lines("{c,d}", "C=Intersect(c,d)", "G=(1,1)", "h=Line(A,G)") + [
        do("move", label="G", to=0), do("move", label="h", to=3), do("move", label="c", to=3)],
    "step-command": TRIANGLE + [line("SetConstructionStep(2)"), line("k=ConstructionStep()"), do("last"),
                                line("q=ConstructionStep(B)"), line("SetConstructionStep(99)")],
    "step-command-undo": TRIANGLE + [line("SetConstructionStep(2)"), do("undo"), do("redo")],
    # The end of a slider does not bind its place.
    "slider-move": lines("k=2", "w=Slider(0,k)", "d=2w") + [
        do("move", label="w", to=0), do("undo"), do("redo"), do("move", label="k", to=2), do("undo")],
    "slider-angle-move": lines("k=2°", "w=Slider(0°,k)", "d=2w") + [
        do("move", label="w", to=0), do("undo"), do("redo"), do("move", label="k", to=2), do("undo")],
    "slider-replace": lines("w=1", "k=2", "d=2w", "w=Slider(0,k)", "k=3", "w=Slider(0,2k)"),
    "slider-read": lines("a=1", "d=2a", "e=d+1", "w=1", "k=2", "w=Slider(0,k)", "d=3w"),
    # A construction saved with all the settings (`geo-app-core`,
    # `protocol::tests::a_saved_file_is_the_one_the_reference_read`).
    "saved": [do("open", xml=(Path(__file__).with_name("protocol") / "saved.xml").read_text(encoding="utf-8")),
              do("next"), do("last"), do("only_breakpoints", on=False), do("first")],
}

directory = Path(__file__).with_name("protocol")
directory.mkdir(exist_ok=True)
(directory / "inputs.json").write_text(
    json.dumps([{"id": name, "actions": actions} for name, actions in CASES.items()], indent=1) + "\n",
    encoding="utf-8")
