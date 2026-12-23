"""Writes inputs.json: the cases of ClipboardProbe.

Each case is a script, the script of another document for the step "other",
and steps. Run `harness.sh clipboard` (in the pinned container) afterwards.
"""

import json
import pathlib

TRIANGLE = ["A=(0,0)", "B=(4,0)", "C=(0,3)", "p=Polygon(A,B,C)"]
SEGMENT = ["A=(1,2)", "B=(3,4)", "s=Segment(A,B)", "C=(9,9)"]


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


def inserted(name, script, other, choice, *steps, scripts=()):
    """Inserts another document, as the desktop's Insert File does."""
    return {
        "id": f"insert-{name}",
        "script": script,
        "other": other,
        "steps": [["other"], *scripts, ["back"], ["insert", choice], *steps],
    }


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
]

if __name__ == "__main__":
    path = pathlib.Path(__file__).with_name("inputs.json")
    path.write_text("[\n" + ",\n".join(json.dumps(case) for case in CASES) + "\n]\n")
