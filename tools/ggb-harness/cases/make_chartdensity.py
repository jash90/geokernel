"""Choices of viewport scale for stacked dots."""

from caselib import Cases

cases = Cases("chartdensity")

for topic, scale in (("normal", 50), ("zoomed", 100)):
    cases.case(topic, [
        "dots = DotPlot({1, 1.15}, true)",
        "P = Element(dots, 2)",
    ], [])
    cases.cases[-1]["view"] = [-400 / scale, 400 / scale,
                               -300 / scale, 300 / scale, scale, scale]

cases.write()
