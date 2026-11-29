#!/usr/bin/env python3
"""Writes cases/reference/functexts.json: spellings of functions and
commands that the kernel does not read.

`asind`, `acosd` and `atand`, also written `arcsind`, `arccosd` and
`arctand`, are the inverse functions in degrees, which the kernel reads as
`sin^-1`, `cos^-1` and `tan^-1` only. `atan2d`, `NRoot`, `ncr` and `npr`
are other spellings of `atan2`, `nroot`, `nCr` and `nPr`. The commands of
two numbers are `Mod`, `Div`, `GCD`, `LCM`, `Max` and `Min` in the kernel,
in any case in GeoGebra.
"""

from caselib import Cases, num

cases = Cases("functexts")
case = cases.case

# The kernel refuses the first of these lines and reads none of the others.
case("spellings", ["a = 0.3", "b = 0.5",
                   "n1 = asind(a)", "n2 = acosd(b)", "n3 = atand(a + b)",
                   "n4 = arcsind(a)", "n5 = arccosd(b)", "n6 = arctand(a + b)",
                   "n7 = atan2d(a, b)", "n8 = NRoot(a, b)", "n9 = ncr(b, a)",
                   "n10 = npr(b, a)"], [])
case("lowercase", [num("a", 3), num("b", 5),
                   "n1 = mod(a, b)", "n2 = div(a, a)", "n3 = gcd(a, b)",
                   "n4 = lcm(a, b)", "n5 = max(a, b)", "n6 = min(a, b)"], [])
cases.write(directory="reference")
