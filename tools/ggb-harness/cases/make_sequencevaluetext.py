"""Text of function trees copied into a list by Sequence."""

from caselib import Cases, setn

cases = Cases("sequencevaluetext")
cases.case("inequality", [
    "a = 2",
    "L = Sequence(y < k * 1.25 * (x + a) - 4, k, 1, 2)",
    "plain = Text(L)",
    "formula = FormulaText(L)",
], [setn("a", 3)])
cases.write()
