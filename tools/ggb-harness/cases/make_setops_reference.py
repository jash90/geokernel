#!/usr/bin/env python3
"""Writes cases/reference/setops.json: the set operators where the kernel
cannot follow yet.

`∈` in a function of `x`, a point object in a region or on a path, a chain
of `⊆` with `==` (lists compared), and functions that are equal only as
the CAS finds them. The cases call no command whose form the command
matrix counts as done (`no_done_form_is_called_by_a_known_gap`).
"""

from caselib import Cases, mv, pt

cases = Cases("setops")
case = cases.case

case("function", ["l = {1, 2, 3}", "f(x) = x ∈ l", "v = f(1)", "w = f(5)",
                  "g(x) = If(x ∈ l, 1, 0)", "n = g(2)", "k = g(9)"],
     [{"action": "redefine", "line": "l = {4, 5}"}])
# A point object is in a conic's region and on a path; a point expression
# is not accepted.
case("region", [pt("O", 0, 0), pt("A", 1, 0), pt("B", 3, 0), pt("C", 0, 3),
                "k = Circle(O, B)", "g = Line(A, C)", "s = Segment(A, B)",
                "p = Polygon(O, A, C)", pt("P", 1, 1), "ba = P ∈ k", "bb = P ∈ g",
                "bc = P ∈ s", "be = P ∈ p", "bf = P ∈ {P}"],
     [mv("P", 3, 1), mv("P", 1, 0), mv("P", 0.5, 0.5), mv("P", 5, 5), mv("P", 1, 1)])
# `⊆` chains with `==`, which compares the shared list.
case("chain", ["l = {1, 2, 3}", "ba = {1} ⊆ l == true", "bb = true == {1} ⊆ l",
               "bc = {1} ⊆ l ≠ {2} ⊆ l", "bd = {1, 2, 3} \\ {3} == true",
               "be = l \\ {2} == {1, 3}"], [])
# Functions that agree at the sample points and are no polynomials: the
# reference asks its CAS, which finds `sin(x)` and `sin(x + 0)` equal.
case("cas", ["p(x) = sin(x)", "q(x) = sin(x + 0)", "r(x) = sin(x)^2 + cos(x)^2",
             "s(x) = 1", "ba = p ∈ {q}", "bb = {p} ⊆ {q}", "bc = {p} \\ {q}",
             "bd = {p, q} \\ {p}", "be = r ∈ {s}"], [])

cases.write(directory="reference")
