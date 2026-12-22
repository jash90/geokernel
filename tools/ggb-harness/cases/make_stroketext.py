"""Text and LaTeX of a pen stroke."""

from caselib import Cases

cases = Cases("stroketext")

cases.case("value", [
    "p = PenStroke(1, 1, 2, 2)",
    "t = Text(p)", "d = Text(p, false)",
    "u = LaTeX(p)", "v = LaTeX(p, false)", "w = LaTeX(p, true, true)",
], [])

cases.write()
