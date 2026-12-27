"""Helpers for the make_<group>.py scripts that write cases/<group>.json.

The inputs only describe what to run. Snapshots come exclusively from running
GeoGebra through the harness (`harness.sh golden`). The output is
deterministic: a fixed seed and a fixed order, so case ids stay stable as long
as existing topics are only appended to.
"""

import json
import random
import re
from pathlib import Path


def fmt(v):
    """Plain decimal literal for a script line (no exponent notation)."""
    v = round(float(v), 6)
    if v == int(v):
        return str(int(v))
    return ("%.6f" % v).rstrip("0")


def pt(label, x, y):
    return f"{label} = ({fmt(x)}, {fmt(y)})"


def num(label, v):
    return f"{label} = {fmt(v)}"


def mv(label, x, y):
    return {"action": "move", "label": label, "x": float(round(x, 6)), "y": float(round(y, 6))}


def setn(label, v):
    return {"action": "set_number", "label": label, "value": float(v)}


def outlying(label, allowed):
    """Set whether intersections with a segment, ray, arc or sector may lie outside it."""
    return {"action": "outlying_intersections", "label": label, "allowed": bool(allowed)}


def live_case(cases, topic, objects, lines, edits):
    """A case that types `lines` after the `objects` (name to line) they read, then makes
    the `edits` of those objects. Every labelled object is recorded, whatever its class, and a refusal too.
    Without one of the moved objects a free point is moved, so that an undo after a refused line has a step."""
    known = {line.split(" = ")[0].split(":")[0].split("(")[0] for line in lines}
    wanted, queue = set(), " ".join(lines + [edit.get("line", "") for edit in edits])
    while queue:
        found = {name for name in re.findall(r"[A-Za-z][A-Za-z0-9_]*", queue) if name in objects}
        found -= wanted | known
        wanted |= found
        queue = " ".join(objects[name].replace(name, "", 1) for name in found)
    if any("label" in edit for edit in edits) and not any(edit.get("label") in wanted for edit in edits):
        objects, wanted = {"Z": "Z = (7, 7)", **objects}, wanted | {"Z"}
        edits = [{**edit, "label": "Z"} if edit["action"] == "move" else edit for edit in edits]
    cases.case(topic, [line for name, line in objects.items() if name in wanted],
               [{"action": "run", "line": line} for line in lines]
               + [edit for edit in edits if edit.get("label", "") in wanted | {""}])
    cases.cases[-1]["track_live_labels"] = True


class Cases:
    """The cases of one group, written to cases/<group>.json."""

    def __init__(self, group):
        self.group = group
        self.rng = random.Random()
        self.cases = []
        self.counters = {}

    def case(self, topic, script, steps):
        self.counters[topic] = self.counters.get(topic, 0) + 1
        self.cases.append({
            "id": f"{self.group}-{topic}-{self.counters[topic]:03d}",
            "group": self.group,
            "script": script,
            "steps": [{"action": "initial"}] + steps,
        })

    def topic(self, name):
        """Starts a topic: re-seeds so each topic's values do not depend on others.

        New cases go at the end of their topic so existing ids keep their meaning.
        """
        self.rng.seed(f"{self.group}-{name}", version=2)

    def r2(self, lo=-8.0, hi=8.0):
        return round(self.rng.uniform(lo, hi), 2)

    def rp(self, lo=-8.0, hi=8.0):
        return (self.r2(lo, hi), self.r2(lo, hi))

    def write(self, directory=None):
        out = Path(__file__).with_name(f"{self.group}.json")
        if directory is not None:
            out = out.parent / directory / out.name
            out.parent.mkdir(exist_ok=True)
        lines = ",\n".join("    " + json.dumps(c, separators=(", ", ": ")) for c in self.cases)
        out.write_text('{\n  "cases": [\n' + lines + "\n  ]\n}\n")
        print(f"{len(self.cases)} cases written to {out.name}")
