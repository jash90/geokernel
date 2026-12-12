"""X-moment algorithms inside a list walk."""

from caselib import Cases, setn

cases = Cases("listmoments")
cases.case("pointsfirst", [
    "a = 1",
    "L = If(a > 0, {{(1, 2), (3, 4)}, {2, 3}}, {{2, 3}, {(1, 2), (3, 4)}})",
    "s = Zip(Sxx(l), l, L)",
    "q = Zip(SigmaXX(l), l, L)",
], [setn("a", -1), setn("a", 1)])
cases.case("numbersfirst", [
    "L = {{2, 3}, {(1, 2), (3, 4)}}",
    "s = Zip(Sxx(l), l, L)",
    "q = Zip(SigmaXX(l), l, L)",
], [])
cases.case("sequence", [
    "s = Sequence(Sxx(If(k == 1, {(1, 2), (3, 4)}, {2, 3})), k, 1, 2)",
    "q = Sequence(SigmaXX(If(k == 1, {(1, 2), (3, 4)}, {2, 3})), k, 1, 2)",
], [])
cases.write()
