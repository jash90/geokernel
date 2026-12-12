"""Supplementary t-pairs: free numbers in the XML template.

`GeoNumeric.toValueString` prints a number typed as a decimal literal from its
exact `BigDecimal` (`Kernel.format(BigDecimal, tpl)`); the XML template forces
significant figures, so a whole number that is not a power of ten keeps
`stripTrailingZeros().toString()` (`2.5E+2`). A whole number with a compound
definition prints its fraction string instead.

Writes golden/t-pairs/xmlnumbers-scripts.jsonl; record it with
`GGB_TPAIRS_SCRIPTS=xmlnumbers-scripts.jsonl GGB_TPAIRS_OUT=xmlnumbers.jsonl
tools/ggb-harness/linux-x86_64.sh tpairs`.
"""

import json
import pathlib

FILE = ("source/shared/common-jre/src/test/java/org/geogebra/common/kernel/"
        "geokernel/XmlNumbersTest.java")

METHODS = {
    # literals: whole, a power of ten, negative, large, decimal
    "wholeLiterals": [
        "a = 250", "b = 20", "c = -250", "d = 100", "e = 1200000", "f = 7",
        "g = 0", "h = 1000", "k = 30", "m = -40",
    ],
    "decimalLiterals": [
        "a = 2.50", "b = 0.25", "c = 12.5", "d = 250.0", "e = 0.1", "f = 2.5E2",
    ],
    # compound definitions with a whole value
    "wholeExpressions": [
        "a = 125 * 2", "b = 2500 / 10", "c = 200 + 50", "d = -(250)",
    ],
    # numbers that depend on others
    "dependent": [
        "a = 250", "b = a", "c = a + 0", "d = 2a",
    ],
}


def main():
    out = pathlib.Path(__file__).resolve().parents[3] / "golden" / "t-pairs"
    lines = []
    line = 1
    for test, inputs in METHODS.items():
        steps = []
        for source in inputs:
            steps.append({"line": line, "call": "add", "input": source})
            line += 1
        lines.append(json.dumps({"file": FILE, "test": test, "complete": True,
                                 "steps": steps}, ensure_ascii=False))
    (out / "xmlnumbers-scripts.jsonl").write_text("\n".join(lines) + "\n",
                                                  encoding="utf-8")


if __name__ == "__main__":
    main()
