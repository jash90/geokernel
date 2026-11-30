#!/usr/bin/env python3
"""Writes cases/reference/functexts.json: the functions of the parser's
table that this kernel refuses.

`zeta` is the vendored `Riemann.zeta` and `LambertW` a port from the GNU
Scientific Library; both files carry the GPL, so their numerical methods
are not ported (see DIFFERENCES.md).
"""

from caselib import Cases

cases = Cases("functexts")

# A known gap may not call a form of the command matrix, so these cases
# hold the functions alone.

# `MyMath2.zeta` (the vendored `org.geogebra.common.util.mathIT.Riemann`)
cases.case("zeta", [
    "a = 0.5", "n1 = zeta(2)", "n2 = zeta(-1)", "n3 = zeta(0)", "n4 = zeta(1)",
    "n5 = zeta(-2)", "n6 = zeta(a)", "n7 = zeta(1.5)", "n8 = zeta(20)", "n9 = zeta(60)",
    "u1(x) = zeta(x)",
], [{"action": "set_number", "label": "a", "value": 2.5}])

# `LambertW.branch0` and `branchNeg1` (the vendored GSL `lambert.c`)
cases.case("lambertw", [
    "a = 0.5", "n1 = LambertW(1)", "n2 = LambertW(a)", "n3 = LambertW(-1)", "n4 = LambertW(-1, -1)",
    "n5 = LambertW(-1, 1)", "n6 = LambertW(-1, 0)", "n7 = LambertW(0)", "n8 = LambertW(-2)",
    "n9 = LambertW(10)", "n10 = LambertW(1, 1/0)", "n11 = LambertW(1, 0/0)",
    "u1(x) = LambertW(x)",
], [{"action": "set_number", "label": "a", "value": 1.5}])

cases.write("reference")
