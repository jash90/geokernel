"""Vertex outputs of polygons and polylines whose input lists grow."""

from caselib import Cases, setn

cases = Cases("listvertices")

for command in ("Polygon", "PolyLine"):
    cases.case(command.lower(), [
        "n = 3",
        "L = Take({(0, 0), (2, 0), (2, 2), (0, 2)}, 1, n)",
        f"p = {command}(L)",
        "v = Vertex(p)",
    ], [
        setn("n", 4),
        {"action": "run", "line": "u = y(v_{4})"},
        setn("n", 3),
        setn("n", 4),
    ])

cases.write()
