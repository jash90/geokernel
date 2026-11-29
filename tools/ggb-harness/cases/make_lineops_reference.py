#!/usr/bin/env python3
"""Writes cases/reference/lineops.json: the operators `∥`, `⟂` and `⊗`
where the kernel cannot follow yet.

`⊗` of two lists is the cross product of the two triples in the reference,
and for two lists of two elements the difference of two products put behind
two zeros.
"""

from caselib import Cases, mv, pt, setn

cases = Cases("lineops")
case = cases.case

# `MyList.vectorProduct`: two lists of three numbers are the two vectors of
# the 3D cross product; two lists of two elements give {0, 0, difference},
# whatever their elements are. Lists of different lengths give {}.
# The case calls no command whose form the command matrix counts as done
# (`no_done_form_is_called_by_a_known_gap`): a point, not a vector.
case("crosslists", ["ca = {1, 2, 3} ⊗ {4, 5, 6}", "cb = {1, 2} ⊗ {3, 4}",
                    "cc = {(1, 2), (3, 4)} ⊗ {(5, 6), (7, 8)}",
                    "cd = {(1, 2), (3, 4)} ⊗ {(5, 6)}",
                    "u = (1, 2)", "ce = {u, u} ⊗ {(1, 0), (0, 1)}",
                    'ta = "" + ca', 'tb = "" + cb', 'tc = "" + cc', 'td = "" + cd',
                    'te = "" + ce'], [])
cases.write(directory="reference")
