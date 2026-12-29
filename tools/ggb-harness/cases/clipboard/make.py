"""Writes inputs.json: the cases of ClipboardProbe.

Each case is a script, the script of another document for the step "other",
and steps. Run `harness.sh clipboard` (in the pinned container) afterwards.
"""

import json
import pathlib

TRIANGLE = ["A=(0,0)", "B=(4,0)", "C=(0,3)", "p=Polygon(A,B,C)"]
SEGMENT = ["A=(1,2)", "B=(3,4)", "s=Segment(A,B)", "C=(9,9)"]
# Two bisectors, of which the first one is defined.
BISECTORS = [
    "O=(0,0)", "M=(2,1)", "C=(0,2)", "P=(2,3)", "c=Line(O,M)", "h=Line(C,P)", "SetCoords(P,0,2)",
    "t=AngularBisector(c,h)", "SetCoords(P,2,3)", "q=Slope(t)",
]
COPY = ["select", "A", "B", "c", "P"]

# What the window can do before and after an insert or a paste, taken back and done again.
UNDONE = {
    "alone": ([], [["undo"], ["redo"]]),
    "run": ([], [["run", "C=(5,5)"], ["undo"], ["redo"]]),
    "pan": ([], [["pan"], ["pan"], ["undo"], ["undo"], ["redo"], ["redo"]]),
    "axes": ([], [["axes"], ["undo"], ["undo"], ["redo"], ["redo"]]),
    "after-pan": ([["pan"]], [["undo"], ["redo"]]),
    "after-undone-pan": ([["pan"], ["undo"]], [["redo"], ["undo"]]),
    # The label tool and the show/hide tool store their step when they are left.
    "label-tool": ([], [["mode", 28], ["tool-click", "B"], ["mode", 0], ["undo"], ["redo"], ["undo"], ["undo"]]),
    "show-hide-tool": ([], [["mode", 27], ["tool-click", "B"], ["mode", 0], ["undo"], ["redo"], ["undo"], ["undo"]]),
    # Both tools take the objects that are selected when they are chosen.
    "label-selection": ([], [["select", "B"], ["mode", 28], ["mode", 0], ["undo"], ["redo"], ["undo"]]),
    "show-hide-selection": ([], [["select", "B"], ["mode", 27], ["mode", 0], ["run", "C=(3,3)"], ["undo"], ["redo"], ["undo"], ["undo"]]),
}


def copied(name, script, *selected):
    """Copies, pastes twice."""
    return {
        "id": f"clipboard-{name}",
        "script": script,
        "steps": [["select", *selected], ["copy"], ["paste"], ["paste"]],
    }


def into(name, script, other, *selected):
    """Copies and pastes into another document, twice."""
    return {
        "id": f"clipboard-into-{name}",
        "script": script,
        "other": other,
        "steps": [["select", *selected], ["copy"], ["other"], ["paste"], ["paste"]],
    }


def inserted(name, script, other, choice, *steps, scripts=(), before=()):
    """Inserts another document, as the desktop's Insert File does."""
    return {
        "id": f"insert-{name}",
        "script": script,
        "other": other,
        "steps": [["other"], *([["scripts", *scripts]] if scripts else []), ["back"], *before, ["insert", choice], *steps],
    }


def script(label, event, text, language="GGBSCRIPT"):
    return [label, event, language, text]


def unseen(name, *steps, **other):
    """A command of lines that has no defined line yet: the point is in the circle."""
    return {
        "id": f"unseen-{name}",
        "script": ["A=(0,0)", "B=(1,0)", "c=Circle(A,B)", "P=(0.5,0)"],
        "steps": [["run", "t=Tangent(P,c)"], *steps],
        **other,
    }


def moved(point, x):
    return ["run", f"SetCoords({point},{x},0)"]


def scripted_copy(name, objects, label, *events):
    """Pastes an object with scripts, duplicates it and pastes it into another document."""
    scripts = [script(label, event, "SetValue(a, 5)") for event in events]
    return {
        "id": f"clipboard-scripts-{name}",
        "script": ["a=1", *objects],
        "other": ["a=1", "c=2"],
        "steps": [
            ["scripts", *scripts], ["select", label], ["copy"], ["paste"], ["select", label], ["duplicate"],
            ["other"], ["paste"],
        ],
    }


BUTTON = ["a=1", 'b=Button("go")']
# What counts as the name of an object in a script.
WORDS = "\n".join([
    'SetCaption(b, "a is here")', 'c="a"+a+"b\\"a"', "a[1]", "a [1]", "a(2)", "a'=3", "a_1=2",
    "A_{1}=(1,1)", "A_1=(2,2)", "A_2=(3,3)", "A_{1}+A", "A.a", "ab=a+ba+a2", "2a", "#a", "%a%0",
    "\u03b1=\u03b1+\u03b1\u03b2", "a\u00b7b", "a\uff12", "a\u2208b", "\U0001d44ea", "a",
])


DRIVEN = ["X=(x(P)+1,y(P))", "W=(6,5)", "L=Locus(X,P)", "G=(x(P),1)"]
HYPERBOLA_LOCUS = ["A=(1,1)", "B=(4,2)", "f=Hyperbola(A,B,1)", "P=Point(f,0.0004)", *DRIVEN]
IMPLICIT_LOCUS = ["A=(1,1)", "f: x^3 + y^3 - 3 x y = x(A) - 1", "P=Point(f,0.3)", *DRIVEN]

CASES = [
    copied("segment", SEGMENT, "s"),
    copied("segment-with-a-point", SEGMENT, "s", "A"),
    copied("point", SEGMENT, "A"),
    copied("points", SEGMENT, "C", "A"),
    copied("inside", SEGMENT, "A", "B"),
    copied("line", ["A=(0,0)", "B=(1,2)", "l=Line(A,B)"], "l"),
    copied("ray", ["A=(0,0)", "B=(1,2)", "l=Ray(A,B)"], "l"),
    copied("vector", ["A=(0,0)", "B=(1,2)", "v=Vector(A,B)"], "v"),
    copied("circle", ["A=(0,0)", "B=(1,2)", "k=Circle(A,B)"], "k"),
    copied("circle-radius", ["A=(0,0)", "r=2", "k=Circle(A,r)"], "k"),
    copied("circle-radius-selected", ["A=(0,0)", "r=2", "k=Circle(A,r)"], "k", "r"),
    copied("circle-three-points", ["A=(0,0)", "B=(1,2)", "C=(3,0)", "k=Circle(A,B,C)"], "k"),
    copied("ellipse", ["A=(0,0)", "B=(2,0)", "C=(1,2)", "k=Ellipse(A,B,C)"], "k"),
    copied("polygon", TRIANGLE, "p"),
    copied("polygon-side", TRIANGLE, "a"),
    copied("polygon-vertex", TRIANGLE, "B"),
    copied("polygon-vertices", TRIANGLE, "A", "B", "C"),
    copied("regular-polygon", ["A=(0,0)", "B=(2,0)", "p=Polygon(A,B,4)"], "p"),
    copied("regular-polygon-side", ["A=(0,0)", "B=(2,0)", "p=Polygon(A,B,4)"], "g"),
    copied("reflection-side", TRIANGLE + ["q=Reflect(p,C)"], "a'"),
    copied("rigid-polygon", TRIANGLE + ["q=RigidPolygon(p)"], "q"),
    copied("polyline", ["A=(0,0)", "B=(2,0)", "C=(3,3)", "f=PolyLine(A,B,C)"], "f"),
    copied("midpoint", ["A=(0,0)", "B=(2,0)", "M=Midpoint(A,B)"], "M"),
    copied("midpoint-of-segment", SEGMENT + ["M=Midpoint(s)"], "M"),
    copied("chain", SEGMENT + ["M=Midpoint(A,B)", "k=Circle(M,A)", "t=Tangent(C,k)"], "k"),
    copied("intersection", ["A=(0,0)", "k=Circle(A,2)", "l:y=x", "S=Intersect(l,k)"], "S_2"),
    copied("intersection-inputs", ["A=(0,0)", "k=Circle(A,2)", "l:y=x", "S=Intersect(l,k)"], "l", "k"),
    copied("function", ["a=2", "f(x)=a*x^2", "g(x)=f(x)+1"], "g"),
    copied("function-number-selected", ["a=2", "f(x)=a*x^2"], "f", "a"),
    copied("root", ["f(x)=x^3-3x", "R=Root(f)"], "R_2"),
    copied("list", ["A=(0,0)", "B=(1,1)", "L={A,B}"], "L"),
    copied("numbers-list", ["n=3", "L=Sequence(i^2,i,1,n)"], "L"),
    copied("text", ["A=(1,1)", "t=Text(\"a\",A)"], "t"),
    copied("angle", ["A=(0,0)", "B=(1,0)", "C=(0,1)", "w=Angle(B,A,C)"], "w"),
    copied("reflection", TRIANGLE + ["q=Reflect(p,C)"], "q"),
    copied("locus", SEGMENT + ["P=Point(s)", "M=Midpoint(C,P)", "l=Locus(M,P)"], "l"),
    copied("number", ["a=2", "b=a+1"], "b"),
    copied("index-labels", ["A=(0,0)", "A_1=(1,1)", "A_{10}=(2,2)"], "A", "A_{10}"),
    copied("greek", ["w_{2}=3", "w=1", "x_0=w+w_{2}"], "x_0"),
    copied("primes", ["A=(0,0)", "A'=(1,1)", "s=Segment(A,A')"], "s"),
    into("empty", SEGMENT, [], "s"),
    into("taken", SEGMENT, ["B=(7,7)", "s=3"], "s"),
    into("numbers", ["A=(0,0)", "r=2", "k=Circle(A,r)"], ["r=5"], "k"),
    into("function", ["a=2", "f(x)=a*x^2", "g(x)=f(x)+1"], ["f(x)=x"], "g"),
    into("polygon", TRIANGLE, ["a=1", "p=2"], "p"),
    into("indexed", ["A=(0,0)", "A_1=(1,1)", "s=Segment(A,A_1)"], ["A=(5,5)"], "s"),
    into("regular-polygon", ["A=(0,0)", "B=(2,0)", "p=Polygon(A,B,4)"], ["C=(5,5)"], "p"),
    into("intersection", ["A=(0,0)", "k=Circle(A,2)", "l:y=x", "S=Intersect(l,k)"], ["S_1=(1,0)"], "S_2"),
    {
        "id": "clipboard-cut-segment",
        "script": SEGMENT,
        "steps": [["select", "s"], ["cut"], ["paste"], ["paste"]],
    },
    {
        "id": "clipboard-cut-midpoint",
        "script": SEGMENT + ["M=Midpoint(s)"],
        "steps": [["select", "M"], ["cut"], ["paste"]],
    },
    {
        "id": "clipboard-cut-point",
        "script": SEGMENT,
        "steps": [["select", "A"], ["cut"], ["paste"]],
    },
    {
        "id": "clipboard-duplicate",
        "script": TRIANGLE,
        "steps": [["select", "p"], ["duplicate"], ["paste"]],
    },
    {
        "id": "clipboard-after-a-change",
        "script": ["A=(0,0)", "r=2", "k=Circle(A,r)"],
        "steps": [["select", "k"], ["copy"], ["run", "B=(1,1)"], ["paste"], ["paste"]],
    },
    {
        "id": "clipboard-hidden",
        "script": SEGMENT,
        "steps": [["hide", "A", "s"], ["select", "s", "C"], ["copy"], ["paste"]],
    },
    {
        "id": "clipboard-layers",
        "script": SEGMENT,
        "steps": [["layer", "s", 4], ["select", "s"], ["copy"], ["paste"]],
    },
    {
        "id": "clipboard-empty-selection",
        "script": SEGMENT,
        "steps": [["select", "C"], ["copy"], ["select"], ["copy"], ["paste"]],
    },
    {
        "id": "clipboard-there-and-back",
        "script": SEGMENT,
        "other": ["A=(0,0)"],
        "steps": [["select", "s"], ["copy"], ["other"], ["paste"], ["back"], ["paste"]],
    },
    {
        "id": "selection-all",
        "script": TRIANGLE + ["n=2", "M=Midpoint(A,B)"],
        "steps": [["all"], ["invert"], ["select", "A", "p"], ["invert"], ["invert"]],
    },
    {
        "id": "selection-layer",
        "script": TRIANGLE + ["M=Midpoint(A,B)"],
        "steps": [["layer", "M", 3], ["layer", "B", 3], ["select", "M"], ["layer-of-selection"]],
    },
    {
        "id": "selection-ancestors",
        "script": TRIANGLE + ["M=Midpoint(a)", "k=Circle(M,A)", "n=2"],
        "steps": [["select", "k"], ["ancestors"], ["select", "a"], ["ancestors"], ["select", "p", "M"], ["ancestors"]],
    },
    {
        "id": "selection-descendants",
        "script": TRIANGLE + ["M=Midpoint(a)", "k=Circle(M,A)", "n=2"],
        "steps": [["select", "A"], ["descendants"], ["select", "p"], ["descendants"], ["select", "a"], ["descendants"]],
    },
    {
        "id": "selection-locus",
        "script": SEGMENT + ["P=Point(s)", "M=Midpoint(C,P)", "l=Locus(M,P)"],
        "steps": [["select", "l"], ["ancestors"], ["select", "M"], ["descendants"], ["select", "A"], ["descendants"]],
    },
    {
        "id": "selection-show-hide",
        "script": TRIANGLE + ["M=Midpoint(A,B)"],
        "steps": [
            ["select", "p", "a", "M"], ["show-hide"], ["select", "p"], ["show-hide"],
            ["select", "a"], ["show-hide"], ["select", "p", "a", "b"], ["show-hide"],
        ],
    },
    {
        "id": "selection-labels",
        "script": TRIANGLE + ["M=Midpoint(A,B)"],
        "steps": [["select", "p", "a", "M"], ["show-hide-labels"], ["all"], ["show-hide-labels"]],
    },
    {
        "id": "selection-delete",
        "script": TRIANGLE + ["M=Midpoint(A,B)", "n=2"],
        "steps": [["select", "M", "n"], ["delete"], ["select", "a"], ["delete"]],
    },
    # Outputs that got their label after the command had run.
    {
        "id": "late-copy-vertex",
        "script": ["k=-1", "c: (x-1)^2 + k (y-1)^2 = 4", "V=Vertex(c)", "SetValue(k,1)"],
        "steps": [
            ["select", "k", "c", "V_{1}", "V_{2}", "V_{4}", "V_{3}"], ["copy"], ["paste"],
            ["run", "SetValue(k_{1},-1)"], ["select", "V_{7}"], ["delete"],
        ],
    },
    {
        "id": "late-copy-sides",
        "script": ["A=(0,0)", "B=(2,0)", "n=-1", "C=(0,sqrt(n))", "p=Polygon(A,B,C)", "SetValue(n,4)"],
        "steps": [
            ["select", "A", "B", "C", "n", "p", "a", "b", "c"], ["copy"], ["paste"],
            ["run", "SetValue(n_{1},-1)"], ["select", "a_{1}"], ["delete"],
        ],
    },
    # The line that waits for its label in the copy takes no name of the document.
    {
        "id": "late-copy-lines",
        "script": BISECTORS,
        "steps": [
            ["select", "O", "M", "C", "P", "c", "h", "t", "q"], ["copy"], ["paste"],
            ["run", "SetCoords(M_{1},3,1)"], ["run", "SetCoords(M,3,1)"],
        ],
    },
    {
        "id": "late-copy-lines-into",
        "script": BISECTORS,
        "other": ["t=7"],
        "steps": [
            ["select", "O", "M", "C", "P", "c", "h", "t", "q"], ["copy"], ["other"], ["paste"],
            ["run", "SetCoords(M,3,1)"],
        ],
    },
    # The command is in no copy and in no document that is made again, until one
    # of its lines was defined.
    unseen("copy", COPY, ["copy"], ["paste"], moved("P_{1}", 2), moved("P", 2), ["undo"], ["undo"]),
    unseen(
        "copy-touch", COPY, ["copy"], ["paste"],
        moved("P_{1}", 1), moved("P_{1}", 2), moved("P_{1}", 0.5), moved("P_{1}", 2),
    ),
    unseen("copy-point", ["select", "P"], ["copy"], ["paste"], moved("P_{1}", 2), moved("P", 2)),
    unseen("copy-all", ["all"], ["copy"], ["paste"], moved("P_{1}", 2)),
    unseen("duplicate", COPY, ["duplicate"], moved("P_{1}", 2)),
    unseen("cut", COPY, ["cut"], ["paste"], moved("P", 2), ["undo"], ["undo"]),
    unseen("delete", ["select", "P"], ["delete"], ["undo"], moved("P", 2)),
    unseen("undo", ["run", "Q=(5,5)"], ["undo"], moved("P", 2), ["undo"], ["redo"]),
    unseen("seen-copy", moved("P", 2), moved("P", 0.5), COPY, ["copy"], ["paste"], moved("P_{1}", 2)),
    # An insert keeps the command of the document it goes into.
    unseen(
        "insert-into", ["other"], ["back"], ["insert", "rename"], moved("P", 2), ["undo"], ["undo"], moved("P", 2),
        other=["K=(9,9)"],
    ),
    unseen(
        "insert-over", ["other"], ["back"], ["insert", "overwrite"], moved("P", 2), ["undo"], ["undo"], moved("P", 2),
        other=["A=(5,5)", "K=(9,9)"],
    ),
    {
        "id": "unseen-insert",
        "script": ["K=(9,9)"],
        "other": ["A=(0,0)", "B=(1,0)", "c=Circle(A,B)", "P=(0.5,0)"],
        "steps": [["other"], ["run", "t=Tangent(P,c)"], ["back"], ["insert", "rename"], moved("P", 2), ["undo"]],
    },
    {
        "id": "unseen-seen-insert",
        "script": ["K=(9,9)"],
        "other": ["A=(0,0)", "B=(1,0)", "c=Circle(A,B)", "P=(0.5,0)"],
        "steps": [
            ["other"], ["run", "t=Tangent(P,c)"], moved("P", 2), moved("P", 0.5), ["back"],
            ["insert", "rename"], moved("P", 2), ["undo"],
        ],
    },
    # A paste stores no undo step: undo takes the step before it back too.
    {
        "id": "clipboard-undo",
        "script": ["A=(1,1)"],
        "steps": [["run", "B=(2,2)"], ["select", "A"], ["copy"], ["paste"], ["undo"], ["redo"]],
    },
    inserted("free", ["A=(1,1)"], ["C=(4,4)"], "rename"),
    inserted("rename", ["A=(1,1)", "B=(2,2)"], ["A=(3,3)", "C=(4,4)", "s=Segment(A,C)"], "rename"),
    inserted(
        "rename-twice", ["A=(1,1)", "B=(2,2)"], ["A=(3,3)", "C=(4,4)", "s=Segment(A,C)"], "rename",
        ["insert", "rename"],
    ),
    inserted("overwrite", ["A=(1,1)", "B=(2,2)"], ["A=(3,3)", "C=(4,4)", "s=Segment(A,C)"], "overwrite"),
    inserted(
        "overwrite-dependent", ["A=(1,1)", "B=(2,2)", "p=Segment(A,B)"],
        ["A=(3,3)", "B=(4,4)", "p=Segment(A,B)"], "overwrite",
    ),
    # The tool and the selection of the window after an insert.
    inserted("selection", ["A=(1,1)", "B=(2,2)"], ["A=(3,3)"], "rename", before=[["select", "B"]]),
    inserted("mode", ["A=(1,1)", "B=(2,2)"], ["A=(3,3)"], "rename", before=[["mode", 1]]),
    # Neither an insert nor a paste stores a checkpoint.
    inserted(
        "undo-first", ["A=(1,1)"], ["A=(3,3)"], "rename",
        ["undo"], ["redo"], ["run", "B=(2,2)"], before=[["opened"]],
    ),
    {
        "id": "clipboard-undo-first",
        "script": ["A=(1,1)"],
        "steps": [["opened"], ["select", "A"], ["copy"], ["paste"], ["undo"], ["redo"], ["run", "B=(2,2)"]],
    },
    {
        "id": "clipboard-label-selection",
        "script": ["A=(1,1)"],
        "steps": [["opened"], ["select", "A"], ["mode", 28], ["mode", 0], ["run", "B=(2,2)"], ["undo"], ["redo"]],
    },
    *(
        inserted(f"undo-{name}", ["A=(1,1)"], ["A=(3,3)"], "rename", *after, before=[["run", "B=(2,2)"], *before])
        for name, (before, after) in UNDONE.items()
    ),
    *(
        {
            "id": f"clipboard-undo-{name}",
            "script": ["A=(1,1)"],
            "steps": [["run", "B=(2,2)"], ["select", "A"], ["copy"], *before, ["paste"], *after],
        }
        for name, (before, after) in UNDONE.items()
    ),
    inserted("late-lines", ["t=7"], BISECTORS, "rename", ["run", "SetCoords(M,3,1)"]),
    # The scripts of an inserted object name the labels the insert gives.
    inserted(
        "button", ["a=1"], BUTTON, "rename", ["click", "b"],
        scripts=[script("b", "click", "SetValue(a, 5)")],
    ),
    inserted(
        "button-free", ["c=1"], BUTTON, "rename", ["click", "b"],
        scripts=[script("b", "click", "SetValue(a, 5)")],
    ),
    inserted(
        "button-twice", ["a=1"], BUTTON, "rename", ["insert", "rename"], ["click", "b"], ["click", "b_{1}"],
        scripts=[script("b", "click", "SetValue(a, 5)")],
    ),
    inserted(
        "button-in-both", BUTTON, BUTTON, "rename",
        ["scripts", script("b", "click", "SetValue(a, 7)")], ["click", "b_{1}"], ["click", "b"],
        scripts=[script("b", "click", "SetValue(a, 5)")],
    ),
    inserted(
        "button-overwrite", BUTTON + ["c=2"], BUTTON, "overwrite", ["click", "b"],
        scripts=[script("b", "click", "SetValue(a, 5)")],
    ),
    inserted(
        "update", ["a=1", "A=(0,0)"], ["a=1", "A=(1,1)"], "rename",
        ["run", "SetCoords(A,5,5)"], ["run", "SetCoords(A_{1},6,6)"],
        scripts=[script("A", "update", "SetValue(a, 5)")],
    ),
    inserted(
        "events", ["a=1", "A=(0,0)"], ["a=1", "A=(1,1)", "i=InputBox(a)", 't="text"', "k=true"], "rename",
        scripts=[
            script("a", "update", "a=1"), script("a", "dragEnd", "a=2"),
            script("A", "click", "SetValue(a, 3)"), script("A", "update", "SetValue(a, 4)"),
            script("A", "dragEnd", "SetValue(a, 5)"),
            script("i", "click", "SetValue(a, 6)"), script("i", "update", "SetValue(a, 7)"),
            script("i", "change", "SetValue(a, 8)"),
            script("t", "click", "SetValue(a, 9)"), script("t", "update", "SetValue(a, 10)"),
            script("k", "update", "SetValue(a, 11)"),
        ],
    ),
    inserted(
        "javascript", ["a=1", "A=(0,0)"], ["a=1", "A=(1,1)"], "rename",
        scripts=[
            script("A", "click", "ggbApplet.setValue('a', a)", "JAVASCRIPT"),
            script("A", "update", "ggbApplet.setValue('a', a)", "JAVASCRIPT"),
        ],
    ),
    inserted(
        "words", ["a=1", "A_{1}=(0,0)", "A=(0,1)", "\u03b1=2", "A_2=(1,1)"],
        ["a=1", "A_{1}=(1,1)", "A=(2,2)", "\u03b1=3", "A_2=(1,1)", 'b=Button("go")'], "rename",
        scripts=[script("b", "click", WORDS)],
    ),
    inserted(
        "script-index", ["a_1=1"], ["a_1=1", 'b=Button("go")'], "rename", ["click", "b"],
        scripts=[script("b", "click", "SetValue(a_1, 5)")],
    ),
    # A label with braces or a prime is no word, so its script keeps the
    # name and changes the object the document had.
    inserted(
        "script-braces", ["a_{1}=1", "A'=(0,0)"], ["a_{1}=1", "A'=(0,0)", 'b=Button("go")'], "rename", ["click", "b"],
        scripts=[script("b", "click", "SetValue(a_{1}, 5)\nSetCoords(A', 3, 3)")],
    ),
    # The parts of such a label are words: `A` in `A'`.
    inserted(
        "script-part", ["A=(1,1)", "A'=(0,0)"], ["A=(1,1)", "A'=(0,0)", 'b=Button("go")'], "rename", ["click", "b"],
        scripts=[script("b", "click", "SetCoords(A', 3, 3)")],
    ),
    inserted(
        "script-quoted", ["a=1"], BUTTON, "rename", ["click", "b"],
        scripts=[script("b", "click", 'Execute({"SetValue(a, 5)"})')],
    ),
    # The copy of an object leaves its scripts behind, that of a boolean or
    # a text keeps them with the names they have.
    scripted_copy("button", ['b=Button("go")'], "b", "click", "update"),
    scripted_copy("input-box", ["i=InputBox(a)"], "i", "click", "update", "change"),
    scripted_copy("point", ["A=(1,1)"], "A", "click", "update", "dragEnd"),
    scripted_copy("number", ["n=3"], "n", "update", "dragEnd"),
    scripted_copy("function", ["f(x)=x^2"], "f", "click", "update"),
    scripted_copy("boolean", ["k=true"], "k", "update"),
    scripted_copy("dependent-boolean", ["m=a>0"], "m", "update"),
    scripted_copy("text", ['t="text"'], "t", "click", "update"),
    scripted_copy("dependent-text", ['u="v"+a'], "u", "update"),
    # Pasting computes every point again, also one that a locus moved.
    copied("moved-driver", HYPERBOLA_LOCUS, "W"),
    copied("moved-driver-implicit", IMPLICIT_LOCUS, "W"),
    {
        "id": "clipboard-scripts-cut",
        "script": BUTTON,
        "steps": [["scripts", script("b", "click", "SetValue(a, 5)")], ["select", "b"], ["cut"], ["paste"]],
    },
]

# InternalClipboard suppresses the dynamic channels and the condition
# along with the scripts. A file insert still reads the entire XML.
for title, line, label in [
    ("point", "A=(2,3)", "A"), ("function", "f(x)=x^2", "f"),
    ("text", 't="hello"', "t"), ("boolean", "b=true", "b"),
    ("button", 'p=Button("go")', "p"), ("list", "l={1,2}", "l"),
    ("dependent", "B=(a,2)", "B"),
]:
    style = [
        ["run", f"SetDynamicColor({label},a,0,1-a)"],
        ["run", f"SetConditionToShowObject({label},k)"],
    ]
    for action, steps in [
        ("paste", [["select", label], ["copy"], ["paste"], ["undo"], ["redo"],
                   ["run", "SetValue(a,0)"], ["run", "SetValue(k,false)"]]),
        ("duplicate", [["select", label], ["duplicate"], ["undo"], ["redo"]]),
        ("cross", [["select", label], ["copy"], ["other"], ["paste"]]),
        ("together", [["select", "a", "k", label], ["copy"], ["other"], ["paste"]]),
    ]:
        CASES.append({
            "id": f"clipboard-style-{title}-{action}", "script": ["a=1", "k=true", line],
            "other": ["D=(8,9)"], "steps": style + steps,
        })

    for action, steps in [
        ("hidden", [["run", "SetValue(k,false)"], ["select", label],
                    ["copy"], ["paste"], ["run", "SetValue(a,0)"]]),
        ("cut", [["select", label], ["cut"], ["paste"]]),
    ]:
        CASES.append({
            "id": f"clipboard-style-{title}-{action}", "script": ["a=1", "k=true", line],
            "steps": style + steps,
        })
    CASES.append({
        "id": f"clipboard-style-{title}-insert", "script": ["D=(8,9)"],
        "other": ["a=1", "k=true", line],
        "steps": [["other"], *style, ["back"], ["insert", "rename"],
                  ["run", "SetValue(a,0)"], ["run", "SetValue(k,false)"]],
    })

    CASES.append({
        "id": f"clipboard-style-{title}-rename", "script": ["a=0", "k=false", "D=(8,9)"],
        "other": ["a=1", "k=true", line],
        "steps": [["other"], *style, ["back"], ["insert", "rename"],
                  ["run", "SetValue(a_{1},0)"], ["run", "SetValue(k_{1},false)"],
                  ["run", "SetValue(a,1)"], ["run", "SetValue(k,true)"],
                  ["undo"], ["redo"]],
    })

# Reusing a freed label must not revive the appearance of the original.
for action, steps in [
    ("reuse", [["select", "A"], ["copy"], ["run", "Delete(A)"], ["paste"],
               ["undo"], ["undo"], ["redo"], ["redo"]]),
    ("cutundo", [["select", "A"], ["cut"], ["paste"], ["undo"], ["undo"],
                 ["redo"], ["redo"]]),
    ("inputrename", [["run", 'Rename(a, "b")'], ["run", "SetValue(b,0)"],
                     ["run", "a=1"], ["select", "A"], ["copy"], ["paste"]]),
]:
    CASES.append({
        "id": "clipboard-style-point-" + action, "script": ["a=1", "k=true", "A=(2,3)"],
        "steps": [["run", "SetDynamicColor(A,a,0,1-a)"],
                  ["run", "SetConditionToShowObject(A,k)"], *steps],
    })

# Track the live step, not just the point coordinates. A paste can
# read different labels in the destination or arrive without the inputs.
for family, expression, inputs in [
    ("scalar", "n+1", ["n"]),
    ("length", "Length[L]", ["L"]),
    ("sum", "Sum[L]", ["L"]),
    ("map", "Sum[f(L)]", ["L", "f"]),
    ("slope", "Slope[FitLine[S]]", ["S"]),
]:
    selection = ["select", "n", *[name for name in inputs if name != "n"], "A"]
    only = ["select", "A"]
    for action, steps in [
        ("paste", [only, ["copy"], ["paste"], ["run", "SetValue(n,3)"], ["undo"], ["redo"]]),
        ("duplicate", [only, ["duplicate"], ["run", "SetValue(n,3)"]]),
        ("cut", [only, ["cut"], ["paste"], ["run", "SetValue(n,3)"]]),
        ("joint", [selection, ["copy"], ["paste"], ["run", "SetValue(n,3)"]]),
        ("cross", [only, ["copy"], ["other"], ["paste"]]),
        ("collision", [only, ["copy"], ["other"], ["paste"], ["run", "SetValue(n,4)"]]),
        ("together", [selection, ["copy"], ["other"], ["paste"], ["run", "SetValue(n,4)"]]),
    ]:
        other = ["D=(8,9)"]
        if action in ("collision", "together"):
            other.extend(["n=3", "L={n,6}", "f(x)=10x", "S={(1,n),(2,6)}"])
        CASES.append({
            "id": f"clipboard-step-{family}-{action}",
            "script": ["n=2", "L={2,n,8}", "f(x)=x^2+n", "S={(1,n),(2,8)}", "A=(0,0)"],
            "other": other,
            "steps": [["vertical", "A", expression], *steps],
        })

# InternalClipboard checks the direct algorithm inputs. A literal or
# an anonymous dependent expression can be missing from the selection
# even when all of the named ancestors were copied.
for title, definition in [
    ("numeric", "{n,2}"), ("names", "{n,n}"), ("copy", "{n,m}"),
    ("dependent", "{n,m+1}"), ("points", "{(n,m),(2,3)}"),
    ("list", "{{n,m},{n,n}}"), ("computed", "Sequence(n,m)"),
    ("nested", "Reverse({n,m})"), ("literal", "{(n,m)}"),
    ("reused", "{A,B}"), ("moved", "{A,A+(1,2)}"),
    ("sequence", "Sequence(n*k,k,1,m)"), ("number", "n+m"),
    ("size", "Length({n,m})"), ("one", "{n}"), ("repeat", "{n,n,n}"),
]:
    CASES.append({
        "id": "clipboard-step-algorithm-" + title,
        "script": ["n=2", "m=4", "A=(0,0)", "B=(1,3)", f"L={definition}"],
        "steps": [["select", "n", "m", "A", "B"], ["copy"], ["paste"],
                  ["undo"], ["redo"]],
    })

# Once a paste lost the unresolved step, adding that name back to
# the destination must not attach a new reference.
for title, expression in [("number", "n+1"), ("list", "Sum[L]"),
                          ("mapped", "Sum[f(L)]")]:
    CASES.append({
        "id": "clipboard-step-late-" + title,
        "script": ["n=2", "L={2,n,8}", "f(x)=x^2+n", "A=(0,0)"],
        "other": ["D=(8,9)"],
        "steps": [["vertical", "A", expression], ["select", "A"], ["copy"],
                  ["other"], ["paste"], ["run", "n=5"], ["run", "L={n,6}"],
                  ["run", "f(x)=10x"], ["undo"], ["redo"]],
    })

# Compare direct algorithm inputs with constants and unnamed objects
# inside the same expression. Changing a pasted number reads the new
# dependencies without changing the original inputs.
for title, definition in [
    ("expr-constant", "n+6"), ("command-constant", "Sequence(n,6)"),
    ("command-expression", "Sequence(n,m+1)"), ("point-sum", "A+(1,2)"),
    ("point-coordinates", "(n,m)"), ("segment-named", "Segment(A,B)"),
    ("segment-local", "Segment(A,A+(1,2))"), ("circle-number", "Circle(A,n)"),
    ("circle-constant", "Circle(A,2)"), ("list-sum", "{n,m}+1"),
    ("distance-sum", "Distance(A,B)+n"), ("parameters", "n*x+m"),
    ("cosine", "cos(n)"), ("root", "sqrt(n+1)"),
    ("abs", "abs(m-n)"), ("evaluate", "If(n>1,m,n)"),
    ("distance-local", "Distance(A,B+(1,2))"), ("distance-named", "Distance(A,B)"),
    ("midpoint", "Midpoint(A,B)"), ("midpoint-local", "Midpoint(A,(1,1))"),
]:
    CASES.append({
        "id": "clipboard-input-" + title,
        "script": ["n=2", "m=4", "A=(0,0)", "B=(1,3)", f"K={definition}"],
        "steps": [["select", "n", "m", "A", "B"], ["copy"], ["paste"],
                  ["run", "SetValue(n_{1},3)"], ["undo"], ["redo"]],
    })

# Only part of a step's input graph crosses to a document where the
# same names already exist. Distinguish the two documents by changing
# the original number, the existing number and any pasted copy.
for title, names in [
    ("point", []), ("number", ["n"]), ("list", ["L"]), ("function", ["f"]),
    ("both", ["L", "f"]), ("all", ["n", "L", "f"]),
    ("list-number", ["n", "L"]), ("function-number", ["n", "f"]),
]:
    steps = [["vertical", "P", "Sum[f(L)]"], ["select", "P", *names], ["copy"],
             ["other"], ["paste"], ["run", "SetValue(n,6)"], ["undo"], ["redo"]]
    if "n" in names:
        steps.append(["run", "SetValue(n_{1},3)"])
    steps.extend([["back"], ["run", "SetValue(n,4)"], ["other"]])
    CASES.append({
        "id": "clipboard-step-binding-" + title,
        "script": ["n=2", "L={2,n,8}", "f(x)=x^2+n", "P=(0,0)"],
        "other": ["n=5", "L={3,n,5}", "f(x)=3 x+2"],
        "steps": steps,
    })

# A missing step input can have the same spelling as a fresh paste
# label. The source and destination need not contain the same labels.
for title, step, selected, other in [
    ("taken", "k_{1}", ["k", "P"], ["k=5"]),
    ("existing", "k_{1}", ["k", "P"], ["k=5", "k_{1}=6"]),
    ("self", "y(P)+k", ["P", "k"], ["P=(5,10)", "k=5"]),
    ("self-name", "x(P)", ["P"], ["P=(6,3)"]),
    ("list", "Length[T_{1}]", ["T", "P"], ["T={2,3}"]),
    ("list-name", "Length[T_{1}]", ["T", "P"], ["T={2,3}", "T_{1}={4}"]),
]:
    CASES.append({
        "id": "clipboard-step-conflict-" + title,
        "script": ["k=1", "k_{1}=2", "P=(1,3)", "T={1,2,3}", "T_{1}={6,7,8,9}"],
        "other": other,
        "steps": [["vertical", "P", step], ["select", *selected], ["copy"], ["other"],
                  ["paste"], ["run", "Q=(6,2)"], ["undo"], ["redo"]],
    })

# The index of a sequence is local, even in a document containing a
# number of the same name.
for title, extra in [("local", []), ("name", ["k=4"])]:
    CASES.append({
        "id": "clipboard-iterator-" + title,
        "script": ["a=1", "b=3", "L=Sequence(k,k,a,b)", *extra],
        "steps": [["select", "a", "b"], ["copy"], ["paste"], ["undo"], ["redo"]],
    })

# Lists without drawable elements omit the show flag in XML. A paste
# and an undo snapshot both read the file, with different defaults.
for title, definition in [
    ("numbers", "{1,2}"), ("dependent", "{n,2}"), ("sequence", "Sequence(n)"),
    ("booleans", "{true,false}"), ("points", "{A,B}"), ("text", '{"a","b"}'),
    ("mixed", "{A,n}"), ("nested", "{{1,2},{3,4}}"),
    ("computed", "{n,2}+1"),
]:
    for action, before in [
        ("hidden", [["hide", "L"]]),
        ("paste", [["select", "L"], ["copy"], ["paste"]]),
    ]:
        CASES.append({
            "id": f"clipboard-list-{title}-{action}",
            "script": ["n=2", "A=(0,0)", "B=(1,3)", f"L={definition}"],
            "steps": before + [["run", "C=(5,4)"], ["undo"], ["redo"]],
        })

# The lower-level paste API stores an explicit checkpoint. Check
# whether a dependent sequence keeps its pasted visibility on redo.
for title, lines, names in [
    ("sequence", ["A=(0,0)", "B=(4,0)", "v=Vector(A,B)", "n=3",
                  "L=Sequence(i^2,i,1,n)"], ["L"]),
    ("iterator", ["k=3", "t=1", "f(x)=x^2+k", "l1=Sequence(k,k,1,5)",
                  'T="k = " + k'], ["f", "l1", "T", "k", "t"]),
    ("names", ["n=3", "m=4", "L={n,m}"], ["L"]),
    ("member", ["n=3", "L={n,1}"], ["L"]),
    ("points", ["n=3", "L=Sequence((k,k),k,1,n)"], ["L"]),
]:
    CASES.append({
        "id": "clipboard-checkpoint-" + title,
        "script": lines,
        "steps": [["select", *names], ["copy"], ["paste"], ["store"], ["undo"], ["redo"]],
    })

# SelectionManager follows construction algorithms. Endpoints of a
# free slider are listeners. CopyPasteD resolves their names in the
# destination after reading any explicitly copied inputs.
SLIDER = ["k=2", "m=4", "b=2k", "w=Slider(k,m,k/10)", "d=2w"]
SELECT_W = ["select", "w"]
OTHER_SLIDER = ["k=3", "m=10"]
MOVE_K = ["run", "SetValue(k,3)"]


def slider_case(title, steps, script=SLIDER, other=None):
    case = {"id": "clipboard-slider-" + title, "script": script, "steps": steps}
    if other is not None:
        case["other"] = other
    CASES.append(case)


for title, steps in [
    ("ancestors", [SELECT_W, ["ancestors"]]),
    ("descendants", [["select", "k"], ["descendants"]]),
    ("reader", [["select", "d"], ["ancestors"], ["descendants"]]),
    ("same", [SELECT_W, ["copy"], ["paste"], ["paste"], MOVE_K, ["undo"], ["redo"]]),
    ("changed", [SELECT_W, ["copy"], MOVE_K, ["paste"], ["undo"], ["redo"]]),
    ("duplicate", [SELECT_W, ["duplicate"], MOVE_K]),
    ("cut", [SELECT_W, ["cut"], ["undo"], ["redo"], ["undo"]]),
    ("delete", [SELECT_W, ["delete"], ["undo"], ["redo"]]),
    ("cut-paste", [SELECT_W, ["cut"], ["paste"], MOVE_K, ["undo"], ["redo"]]),
    ("cut-end", [["select", "k"], ["cut"], ["undo"], MOVE_K, ["undo"], ["redo"]]),
    ("cut-reader", [["select", "d"], ["cut"], ["undo"], ["redo"]]),
    ("reselect", [SELECT_W, ["cut"], ["select", "m"], ["undo"], ["redo"]]),
    ("cleared", [SELECT_W, ["cut"], ["select"], ["undo"]]),
    ("rename", [SELECT_W, ["copy"], ["run", 'Rename(k,"n")'], ["paste"],
                ["run", "SetValue(n,3)"], ["undo"], ["redo"]]),
    ("lost-end", [SELECT_W, ["copy"], ["select", "k"], ["delete"], ["paste"],
                  ["undo"], ["redo"]]),
]:
    slider_case(title, steps)

for target, other in [("empty", []), ("conflict", OTHER_SLIDER)]:
    for source, inputs in [("alone", []), ("min", ["k"]), ("max", ["m"]),
                           ("both", ["k", "m"])]:
        steps = [["select", "w", *inputs], ["copy"], ["other"], ["paste"],
                 ["run", "SetValue(w,10)"]]
        if other or "k" in inputs:
            steps.append(["run", "SetValue(k,4)"])
        steps += [["run", "SetValue(w,-10)"], ["undo"], ["redo"]]
        slider_case(target + "-" + source, steps, other=other)

for title, definition in [
    ("expressions", "w=Slider(k+1,m+2,k/10)"),
    ("dependent", "w=Slider(0,b,0.1,2)"),
    ("mixed", "w=Slider(k,b,k/10,m/10)"),
]:
    script = SLIDER[:3] + [definition, "d=2w"]
    slider_case(title, [SELECT_W, ["copy"], ["other"], ["paste"], ["store"],
                        ["undo"], ["redo"]], script, [])
    slider_case(title + "-live", [SELECT_W, ["copy"], ["other"], ["paste"], ["paste"],
                                  ["run", "SetValue(k,5)"], ["run", "SetValue(m,7)"],
                                  ["undo"], ["redo"]], script, OTHER_SLIDER + ["b=8"])

# A real formula input still counts even if it is also a slider end.
MIXED = SLIDER[:3] + ["w=Slider(0,b,0.1,2)", "d=3w", "h=Slider(0,10,k/10)",
                      "e=b+w", "q=Slider(0,d)", "r=d+q"]
for name, action in [("b", "descendants"), ("e", "ancestors"), ("r", "ancestors")]:
    slider_case("formula-" + name, [["select", name], [action]], MIXED)

# A cut can delete a slider that removeFixedSliders omitted from the copy.
LOCKED = SLIDER[:3] + ["w=Slider(k*10°,m*10°,k*1°)", "d=2w"]
for action in ["cut", "copy", "duplicate"]:
    slider_case("angle-" + action, [["select", "k"], ["copy"], SELECT_W, [action],
                                    ["paste"], ["undo"], ["redo"]], LOCKED)
slider_case("angle-reader", [["select", "d"], ["copy"], ["other"], ["paste"],
                             ["store"], ["undo"], ["redo"]], LOCKED, [])
slider_case("empty-selection", [["select", "k"], ["copy"], ["select"], ["copy"],
                                ["paste"]])

# A named, non-numeric object reads as an anonymous undefined end.
COPY_OTHER = [SELECT_W, ["copy"], ["other"], ["paste"], ["store"]]
UNDO_REDO = [["undo"], ["redo"]]
for kind, arg in [("point", "(1,2)"), ("list", "{1,2}"), ("undefined", "?")]:
    slider_case("target-" + kind, COPY_OTHER + UNDO_REDO, other=["k=" + arg, "m=10"])

# The same number can be a real input to the expression and a listener
# of the slider. Only the expression is written for a dependent number.
FORMULA_SLIDER = SLIDER[:3] + ["w=2b", *SLIDER[3:]]
slider_case("expression-parents", [SELECT_W, ["ancestors"]], FORMULA_SLIDER)
slider_case("expression-copy", COPY_OTHER + UNDO_REDO, FORMULA_SLIDER, OTHER_SLIDER)

# A checkbox is a NumberValue but does not notify min/max listeners.
CHANGE_CHECKBOX = [["run", "SetValue(k,true)"], *UNDO_REDO]
slider_case("checkbox-paste", COPY_OTHER + CHANGE_CHECKBOX,
            ["k=-1", "w=Slider(k,10)", "d=2w"], ["k=false"])
slider_case("checkbox-bound", [SELECT_W, ["copy"], ["paste"], ["store"],
                               *CHANGE_CHECKBOX], ["k=false", "w=Slider(k,10)", "d=2w"])

# When two names compete for the same index, the first selected wins it.
for order, (i, j) in [("forward", (0, 1)), ("reverse", (1, 0))]:
    names = ["k_{1}", "k"]
    slider_case("indices-" + order, [["select", names[i], names[j]], *COPY_OTHER[1:],
                                     *UNDO_REDO],
                ["k_{1}=2", "k=Slider(k_{1},10,k_{1}/10)", "d=2k"], ["k=7"])
    names = ["A_{2}", "A_{10}"]
    CASES.append({
        "id": "clipboard-reserved-indices-" + order,
        "script": ["A_{2}=(0,0)", "A_{10}=(1,0)"],
        "steps": [["select", names[i], names[j]], ["copy"], ["paste"], ["store"], *UNDO_REDO],
    })

# Change the class of an end while the slider is its only reader, and
# while the expression of the other end also reads it. Construction.replace
# takes different paths. Observe the next edit, reload or paste in each.
for end, slider in [("min", "w=Slider(k,10)"), ("max", "w=Slider(-10,k)"),
                    ("two", "w=Slider(k,k+10)")]:
    for kind, first, change in [
        ("boolean", "k=false", ["k=3"]),
        ("toggled", "k=true", ["k=false", "k=4"]),
        ("number", "k=2", ["k=false"]),
    ]:
        for action, more in [("history", UNDO_REDO), ("read", [["opened"]]),
                             ("copy", COPY_OTHER)]:
            steps = [["run", line] for line in change]
            steps += [["run", "SetValue(k,7)"], *more, ["run", "SetValue(k,8)"]]
            slider_case(f"replace-{end}-{kind}-{action}", steps, [first, slider],
                        ["k=6"] if action == "copy" else None)

# FileAppState keeps a typed assignment even if its value and XML match
# the last checkpoint. The point makes the second undo observable.
for title, first, assignment in [
    ("false", "k=false", "k=false"),
    ("true", "k=true", "SetValue(k,true)"),
    ("number", "k=2", "k=2"),
    ("set", "k=2", "SetValue(k,2)"),
    ("slider", "k=Slider(0,10)", "k=0"),
]:
    slider_case("repeated-" + title, [["run", assignment], ["opened"],
                                      ["run", assignment], *UNDO_REDO,
                                      ["run", "P=(2,2)"], ["run", assignment],
                                      ["undo"], ["undo"], ["redo"]],
                [first, "w=Slider(k,10)"])

# Two changes after a paste exercise the hidden constants of both sliders.
# The same changes without a paste check the independent history of the end.
for title, first, slider, change, again in [
    ("number-text", "k=2", "w=Slider(k,10)", 'k="a"', 'k="b"'),
    ("number-vector", "k=2", "w=Slider(-10,k)", "k=Vector((1,2))", "k=Vector((3,4))"),
    ("number-point", "k=2", "w=Slider(k,10)", "k=Point({1,2})", "k=Point({3,4})"),
    ("boolean-text", "k=true", "w=Slider(-10,k)", 'k="yes"', 'k="no"'),
    ("boolean-point", "k=true", "w=Slider(k,10)", "k=Point({0,1})", "k=Point({2,-1})"),
    ("boolean-angle", "k=false", "w=Slider(-10,k)", "k=30°", "k=90°"),
]:
    for mode, before in [("single", []), ("paste", [SELECT_W, ["copy"], ["paste"]])]:
        steps = before + [["run", change], ["run", again], ["undo"], ["redo"], ["opened"]]
        slider_case(f"retype-{title}-{mode}", steps, [first, slider])

# The input bar stores undo info for every line with a result. A command
# returns an empty array and a label its object, so an equal XML is a step
# as well. The line before makes the end of the second or third undo visible.
TYPED = {
    "label": ["C"],
    "label-new": ["g"],
    "step-before": ["SetConstructionStep(2)"],
    "step-none": ["SetConstructionStep(0)"],
    "step-same": ["SetConstructionStep(4)"],
    "step-past": ["SetConstructionStep(99)"],
    "step-then-value": ["SetConstructionStep(2)", "SetValue(A,(1,1))"],
    "select": ["SelectObjects(C,g)"],
    "select-none": ["SelectObjects()"],
    "select-then-point": ["SelectObjects(C)", "P=(2,2)"],
    "click-script": ["RunClickScript(C)"],
    "update-script": ["RunUpdateScript(C)"],
    "seed": ["SetSeed(7)"],
    "animation": ["StartAnimation(false)"],
    "update": ["UpdateConstruction()"],
    "rename": ['Rename(C,"C")'],
    "relation": ["Relation(A,B)"],
    "trace": ["SetTrace(C,false)"],
    "fixed": ["SetFixed(C,false)"],
    "value": ["SetValue(C,(1,3))"],
    "coords": ["SetCoords(C,1,3)"],
    "in-view": ["SetVisibleInView(C,1,true)"],
    "active-view": ["SetActiveView(1)"],
    # The file of a turtle does not say where it looks.
    "turtle": ["T=Turtle()", "a=x(T)", "TurtleForward(T,3)", "TurtleLeft(T,pi/2)"],
    "axes": ["ShowAxes(false)"],
    "axes-same": ["ShowAxes(true)"],
    "grid": ["ShowGrid(true)"],
    "grid-same": ["ShowGrid(false)"],
    "pan": ["Pan(10,20)"],
    "pan-same": ["Pan(0,0)"],
    "center": ["CenterView(C)"],
    # The timer of a zoom ticks after the line has stored its own step.
    "zoom": ["ZoomIn(2)"],
    "zoom-same": ["ZoomIn(1)"],
    "zoom-undefined": ["ZoomIn(?)"],
    "zoom-out": ["ZoomOut(2)"],
    "zoom-point": ["ZoomIn(2,C)"],
    "zoom-out-point": ["ZoomOut(1,C)"],
    "zoom-zero": ["ZoomIn(0,C)"],
    "zoom-out-zero": ["ZoomOut(0,C)"],
    "zoom-bounds": ["ZoomIn(-3,-2,7,5)"],
    "zoom-space": ["ZoomIn(0,0,0,1,1,1)"],
    "zoom-then-point": ["ZoomIn(2)", "P=(2,2)"],
    "zoom-if": ["If(true,ZoomIn(2))"],
    "zoom-if-false": ["If(false,ZoomIn(2))"],
    "zoom-execute": ['Execute({"ZoomIn(2)","P=(2,2)"})'],
    "ratio": ["SetAxesRatio(1,2)"],
    "ratio-x": ["SetAxesRatio(2,1)"],
    "ratio-same": ["SetAxesRatio(1,1)"],
    # The standard view is stored before the view moves, twice.
    "standard": ["ZoomIn()"],
    "standard-again": ["ZoomIn()", "ZoomIn()"],
    "standard-then-point": ["ZoomIn()", "P=(2,2)"],
    "standard-from-ratio": ["SetAxesRatio(1,2)", "ZoomIn()"],
    "standard-execute": ['Execute({"ZoomIn()","P=(2,2)"})'],
    "grid-standard": ['Execute({"ShowGrid(true)","ZoomIn()"})'],
    "axes-standard": ['Execute({"ShowAxes(false)","ZoomIn()"})'],
    "standard-grid": ['Execute({"ZoomIn()","ShowGrid(true)"})'],
    "grid-copy": ["h(x)=x^2", 'Execute({"ShowGrid(true)","k=CopyFreeObject(h)"})'],
    # The copy of a function and a fill of cells store a step of their own.
    "copy-function": ["h(x)=x^2", "CopyFreeObject(h)"],
    "copy-function-named": ["h(x)=x^2", "k=CopyFreeObject(h)"],
    "copy-point": ["CopyFreeObject(C)"],
    "copy-point-named": ["P=CopyFreeObject(C)"],
    "copy-then-point": ["h(x)=x^2", 'Execute({"k=CopyFreeObject(h)","P=(2,2)"})'],
    "copy-if": ["h(x)=x^2", "If(true,CopyFreeObject(h))"],
    "fill-row": ["FillRow(1,{1,2})"],
    "fill-row-same": ["FillRow(1,{1,2})", "FillRow(1,{1,2})"],
    "fill-row-empty": ["FillRow(1,{})"],
    "fill-row-named": ["r=FillRow(1,{1,2})"],
    "fill-column": ["FillColumn(1,{1,2})"],
    "fill-cells": ["FillCells(A1:B1,7)"],
    "fill-cells-list": ["FillCells(A1:B1,{1,2})"],
    "fill-cells-first": ["FillCells(A1,{{1},{2}})"],
    "fill-execute": ['Execute({"FillRow(1,{1,2})","P=(2,2)"})'],
    "pan-standard": ['Execute({"Pan(10,20)","ZoomIn()"})'],
    # Every zoom of a line starts from the view that the line left, a zoom by
    # a factor and a new ratio on timers of their own.
    "zoom-ratio": ['Execute({"ZoomIn(2)","SetAxesRatio(1,2)"})'],
    "ratio-zoom": ['Execute({"SetAxesRatio(1,2)","ZoomIn(2)"})'],
    "ratio-x-zoom": ['Execute({"SetAxesRatio(2,1)","ZoomIn(2,C)"})'],
    "zoom-twice": ['Execute({"ZoomIn(2)","ZoomIn(2)"})'],
    "zoom-other": ['Execute({"ZoomIn(2)","ZoomOut(4,C)"})'],
    "ratio-twice": ['Execute({"SetAxesRatio(1,2)","SetAxesRatio(1,4)"})'],
    "zoom-pan": ['Execute({"ZoomIn(2)","Pan(10,20)"})'],
    "ratio-pan": ['Execute({"SetAxesRatio(1,2)","Pan(10,20)"})'],
    "pan-zoom": ['Execute({"Pan(10,20)","ZoomIn(2)"})'],
    "zoom-center": ['Execute({"ZoomIn(2)","CenterView(C)"})'],
    "zoom-grid": ['Execute({"ZoomIn(2)","ShowGrid(true)"})'],
    "zoom-standard": ['Execute({"ZoomIn(2)","ZoomIn()"})'],
    "standard-zoom": ['Execute({"ZoomIn()","ZoomIn(2)"})'],
    "ratio-standard": ['Execute({"SetAxesRatio(1,2)","ZoomIn()"})'],
    "zoomed-standard-zoom": ["ZoomIn(4)", 'Execute({"ZoomIn()","ZoomIn(2)"})'],
    "rated-standard-zoom": ["SetAxesRatio(1,2)", 'Execute({"ZoomIn()","ZoomIn(2)"})'],
    "rated-standard-ratio": ["SetAxesRatio(1,2)", 'Execute({"ZoomIn()","SetAxesRatio(1,4)"})'],
    "zoom-then-bounds": ['Execute({"ZoomIn(2)","ZoomIn(-3,-2,7,5)"})'],
    "zoom-read": ['Execute({"ZoomIn(2)","P=CopyFreeObject(Corner(1))"})'],
}
# A view whose bounds follow a number does not move and starts no zoom.
for title, line in [("zoom", "ZoomIn(2)"), ("standard", "ZoomIn()"), ("ratio", "SetAxesRatio(1,2)"),
                    ("pan", "Pan(10,20)"), ("center", "CenterView(C)")]:
    TYPED["followed-" + title] = ["a=2", "ZoomIn(-a,-3,7,5)", line]
    # Bounds that make no view leave it where it is moved.
    if title in ("zoom", "pan", "center"):
        for state, value in [("empty", "a=-10"), ("undefined", "a=?")]:
            TYPED[f"followed-{state}-{title}"] = ["a=2", "ZoomIn(-a,-3,7,5)", value, line, "a=1"]
TYPED["zoom-then-followed"] = ["a=2", 'Execute({"ZoomIn(2)","ZoomIn(-a,-3,7,5)"})']

# A polar grid locks the ratio of the axes.
PLANES = {}
for title, plane in [("polar", {"grid": 2}), ("locked", {"ratio": 2})]:
    for name, line in [("ratio", "SetAxesRatio(1,2)"), ("ratio-same", "SetAxesRatio(1,1)"),
                       ("zoom", "ZoomIn(2)"), ("pan", "Pan(10,20)"), ("standard", "ZoomIn()")]:
        TYPED[f"{title}-{name}"] = [line]
        PLANES[f"{title}-{name}"] = plane

for title, lines in TYPED.items():
    back = len(lines) + 2
    CASES.append({
        "id": "typed-" + title,
        "look": True,
        **({"plane": PLANES[title]} if title in PLANES else {}),
        "script": ["A=(0,0)", "B=(4,0)", "C=(1,3)"],
        "steps": [["run", line] for line in ["g=Line(B,C)", *lines]]
        + [["undo"]] * back + [["redo"]] * back,
    })

if __name__ == "__main__":
    path = pathlib.Path(__file__).with_name("inputs.json")
    path.write_text("[\n" + ",\n".join(json.dumps(case) for case in CASES) + "\n]\n")
