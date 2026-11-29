#!/usr/bin/env python3
"""GeoGebra cases for clipping paths and polygon regions."""

from caselib import Cases, mv, num, pt, setn

cases = Cases("geomclip")
case = cases.case

rect = [pt("A", 0, 0), pt("B", 6, 0), pt("C", 6, 5), pt("D", 0, 5),
        "p = Polygon(A, B, C, D)"]
for path, start, end in (
    ("Line", (-2, 2), (9, 2)),
    ("Line", (9, 2), (-2, 2)),
    ("Ray", (2, 2), (5, 3)),
    ("Segment", (2, 2), (8, 4)),
):
    case("carrier", rect + [pt("U", *start), pt("V", *end), f"l = {path}(U, V)",
                            "s = IntersectPath(l, p)", "t = IntersectPath(p, l)"],
         [mv("U", -2, 0), mv("V", 8, 0), mv("V", -2, 0), mv("V", 8, 7), mv("B", 0, 0)])

case("carrier", [pt("A", 0, 0), pt("B", 5, 0), pt("C", 5, 5), pt("D", 3, 5),
                 pt("E", 3, 2), pt("F", 2, 2), pt("G", 2, 5), pt("H", 0, 5),
                 "p = Polygon(A, B, C, D, E, F, G, H)", pt("U", -2, 3), pt("V", 8, 3),
                 "l = Line(U, V)", "s = IntersectPath(l, p)"],
     [mv("U", -2, 4), mv("V", 8, 4), mv("U", -2, 8), mv("V", 8, 8)])

case("conic", rect + [pt("M", 3, 1), num("r", 2), "k = Circle(M, r)",
                      "s = IntersectPath(p, k)", "t = IntersectPath(k, p)"],
     [mv("M", 3, 4), setn("r", 3), mv("M", -3, 4), setn("r", 8)])
case("conic", rect + [pt("M", 3, 2), num("r", 4), "k = Circle(M, r)",
                      "s = IntersectPath(p, k)"],
     [setn("r", 2), setn("r", 5), mv("M", 5, 3)])

for bounds in ((3, 2, 8, 7), (2, 1, 4, 3), (2, -2, 4, 8), (8, 1, 10, 3)):
    x, y, u, v = bounds
    other = [pt("E", x, y), pt("F", u, y), pt("G", u, v), pt("H", x, v),
             "q = Polygon(E, F, G, H)"]
    case("difference", rect + other + ["s = Difference(p, q)"],
         [mv("E", x - 1, y), mv("F", u + 1, y), mv("C", 4, 5)])
    case("difference", rect + other + [num("r", 1), "bb = r > 0",
                                       "s = Difference(p, q, bb)"],
         [setn("r", -1), mv("G", u, v + 1), setn("r", 1)])
    if x < 6:
        case("polygon", rect + other + ["s = IntersectPath(p, q)"],
             [mv("E", x - 1, y), mv("F", u + 1, y), mv("C", 4, 5)])

case("conic", rect + [pt("M", 1, 1), pt("N", 5, 1), num("r", 3),
                      "k = Ellipse(M, N, r)", "s = IntersectPath(k, p)"],
     [setn("r", 4), setn("r", 2), mv("N", 5, 3), setn("r", 3)])
case("conic", rect + [pt("M", 3, 2), pt("N", 6, 2), pt("O", 3, 5),
                      "k = CircularSector(M, N, O)", "s = IntersectPath(p, k)"],
     [mv("N", 7, 2), mv("O", 3, 6), mv("M", 3, 0)])

# `Union(p, q)`: the reference labels the outputs of a clip when it runs and
# gives labels to outputs that appear later, which the kernel does not do
# (DIFFERENCES.md), so every case starts in the state with the most polygons
# and vertices it reaches.
# Overlapping squares that stay one polygon of at most eight vertices.
case("union", rect + [pt("E", 3, 2), pt("F", 8, 2), pt("G", 8, 7), pt("H", 3, 7),
                      "q = Polygon(E, F, G, H)", "u = Union(p, q)"],
     [mv("E", 2, 2), mv("F", 9, 2), mv("C", 4, 5)])
# Disjoint squares: two polygons, however far they move. (The reference
# loops forever in `ClipperBase.addPath` for an input polygon with an
# undefined vertex, so a union that becomes undefined through its input
# cannot be recorded; the kernel gives an undefined result then.)
case("union", rect + [pt("E", 8, 1), pt("F", 10, 1), pt("G", 10, 3), pt("H", 8, 3),
                      "q = Polygon(E, F, G, H)", "u = Union(p, q)"],
     [mv("E", 7, 1), mv("F", 11, 1), mv("C", 4, 5), mv("G", 12, 5), mv("H", 9, 3)])
# Overlapping, then the second square moves inside the first, then out on
# the other side.
case("union", rect + [pt("E", 3, 2), pt("F", 8, 2), pt("G", 8, 7), pt("H", 3, 7),
                      "q = Polygon(E, F, G, H)", "u = Union(p, q)"],
     [mv("E", 1, 1), mv("F", 5, 1), mv("G", 5, 4), mv("H", 1, 4), mv("H", -1, 4),
      mv("E", -2, 1)])
# A square that reaches the right edge of the rectangle and comes to share
# it, in part and then completely.
case("union", rect + [pt("E", 4, 1), pt("F", 8, 1), pt("G", 8, 4), pt("H", 4, 4),
                      "q = Polygon(E, F, G, H)", "u = Union(p, q)"],
     [mv("E", 6, 1), mv("H", 6, 4), mv("E", 6, -1), mv("H", 6, 5), mv("G", 8, 7),
      mv("F", 7, -2)])
# A disjoint square comes to meet the first at one corner only, overlaps
# it and leaves again. (Created overlapping, the corner state made the
# reference add a second polygon, which the harness cannot record.)
case("union", rect + [pt("E", 8, 3), pt("F", 10, 3), pt("G", 10, 7), pt("H", 8, 7),
                      "q = Polygon(E, F, G, H)", "u = Union(p, q)"],
     [mv("E", 6, 5), mv("E", 2, 2), mv("E", 6, 5), mv("G", 11, 9), mv("E", 9, 4)])
# A square with a notch open to the right and a bar through the notch: the
# union keeps a hole until the bar fills the notch.
case("union", [pt("A", 0, 0), pt("B", 6, 0), pt("C", 6, 2), pt("D", 2, 2),
               pt("E", 2, 4), pt("F", 6, 4), pt("G", 6, 6), pt("H", 0, 6),
               "p = Polygon(A, B, C, D, E, F, G, H)",
               pt("I", 4, -1), pt("J", 5, -1), pt("K", 5, 7), pt("L", 4, 7),
               "q = Polygon(I, J, K, L)", "u = Union(p, q)"],
     [mv("I", 3, -1), mv("L", 3, 7), mv("J", 6, -1), mv("K", 6, 7), mv("I", 2, -1),
      mv("L", 2, 7), mv("L", 4, 7)])
# The labelled form through the states above. The reference restores an
# undo checkpoint and a file by running the command again and matching the
# saved labels to its outputs, so undo, redo and the file round trip come
# while the union still has every output it was created with; then a
# redefinition and the refused forms.
case("union", rect + [pt("E", 3, 2), pt("F", 7, 2), pt("G", 7, 6), pt("H", 3, 6),
                      "q = Polygon(E, F, G, H)", "u = Union(p, q)"],
     [mv("F", 9, 2), mv("G", 9, 6), {"action": "undo"}, {"action": "redo"},
      {"action": "reload_ggb"},
      mv("E", 6, 2), mv("H", 6, 6), mv("F", 10, 2), mv("G", 10, 6),
      mv("E", 6, 4), mv("E", 5, 3), mv("E", 1, 1), mv("F", 4, 1),
      mv("H", 1, 4), mv("G", 4, 4), mv("F", 8, 1), mv("G", 5, 5),
      {"action": "redefine", "line": "F = (5, 2)"},
      {"action": "reject", "line": "w = Union(p)",
       "error": "`Union` does not take 1 argument(s)"},
      {"action": "reject", "line": "w = Union(p, q, q)",
       "error": "`Union` does not take 3 argument(s)"},
      {"action": "reject", "line": "w = Union(A, B)",
       "error": "`A` is a point, expected a polygon"}])
# Polygons built inside the command, as in `CommandsTest.cmdUnion`: their
# points and sides stay unlabelled, so the outputs take the default labels.
case("union", ["u = Union(Polygon((1, 1), (1, 0), (0, 1)), "
               "Polygon((0, 0), (1, 0), (0, 1)))"], [])

cases.write()
