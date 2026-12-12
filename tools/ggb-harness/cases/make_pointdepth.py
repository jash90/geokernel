"""Probe the cost of descending nested compound paths in GeoGebra."""

import sys

from caselib import Cases, setn

cases = Cases("pointdepth")
depths = [int(arg) for arg in sys.argv[1:]] or [128, 256]
for depth in depths:
    lines = ["A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)", "L_{0} = {s}"]
    lines.extend(f"L_{{{i}}} = {{L_{{{i - 1}}}}}" for i in range(1, depth))
    lines += ["t = 0.25", f"P = Point(L_{{{depth - 1}}}, t)"]
    steps = [setn("t", (i + 1) / 32) for i in range(16)]
    cases.case(f"d{depth}", lines, steps)
    cases.cases[-1]["observe"] = ["P"]
cases.write()
