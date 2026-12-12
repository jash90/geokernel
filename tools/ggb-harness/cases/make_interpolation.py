"""Polynomial interpolation through nearly coincident abscissae."""

from caselib import Cases, mv

cases = Cases("interpolation")
cases.case("clustered", [
    "A = (4.18, 5.2365368)",
    "B = (4.178999999999999, 5.238777266100002)",
    "C = (4.181, 5.234293825899999)",
    "p = Polynomial(A, B, C)",
    "L = Coefficients(p)",
], [mv("B", 4.1795, 5.2375), mv("B", 4.18, 5.2365368)])
cases.case("offset", [
    "p = Polynomial((10000, 1), (10001, 3), (10002, 7), (10003, 13), (10004, 21))",
    "L = Coefficients(p)",
], [])
cases.write()
