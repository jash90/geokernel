"""Supplementary input-bar pairs for rationalization and recurring decimals.

Run the Linux wrapper with GGB_TPAIRS_SCRIPTS=symbolicnumbers-scripts.jsonl
and GGB_TPAIRS_OUT=symbolicnumbers.jsonl, followed by the tpairs command.
"""

import json
from pathlib import Path


FILE = ("source/shared/common-jre/src/test/java/org/geogebra/common/kernel/"
        "geokernel/SymbolicNumbersTest.java")

METHODS = {
    "rationalization": [
        "a = 1/sqrt(2)", "b = -3/sqrt(12)", "c = 1/(2+sqrt(3))",
        "d = (-10+sqrt(5))/(-2+sqrt(5))", "e = (2+sqrt(3))/(2+sqrt(2))",
        "f = 1/(sqrt(2)+sqrt(3))", "g = 1/(2sqrt(3))", "h = sqrt(3)/sqrt(2)",
        "j = 1/(sqrt(3)-2)", "k = 2/(2-sqrt(3))", "m = 7/(-3+sqrt(5))",
    ],
    "dependentRadicand": ["a = 8", "b = 1/sqrt(a)", "a = 4", "b", "a = 2", "b"],
    "recurringDecimals": [
        "a = 0.3̅", "b = 1.23̅4̅", "c = -0.01̅6̅", "d = 0.3̅ + 0.1̅6̅",
        "e = 0.9̅", "f = -0.3̅", "g = 0.1̅ + 1/2", "h = a + 1/6",
    ],
}


def main():
    out = Path(__file__).resolve().parents[3] / "golden" / "t-pairs"
    lines = []
    line = 1
    for test, inputs in METHODS.items():
        steps = []
        for source in inputs:
            steps.append({"line": line, "call": "add", "input": source})
            line += 1
        lines.append(json.dumps({"file": FILE, "test": test, "complete": True,
                                 "steps": steps}, ensure_ascii=False))
    (out / "symbolicnumbers-scripts.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
