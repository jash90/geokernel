"""Angle sliders created with a flag and with an angle endpoint."""

from caselib import Cases, setn
from scriptlib import look, run

cases = Cases("scriptangles")

cases.case("slider", ["n = 2"], [
    run("a = Slider(0, 5, 1, 1, 120, true, false)"),
    look("a", "slider_width", "horizontal", "visible", "label_mode"),
    run("b = Slider(0, 360°, 1, 1, 140)"),
    look("b", "slider_width", "horizontal", "visible", "label_mode"),
])

cases.case("animation", ["h = 0.25", "v = 2"], [
    run("a = Slider(0, 5, h, v, 120, true)"),
    {"action": "slider_animation", "label": "a"},
    setn("h", 0.5),
    setn("v", 3),
    {"action": "slider_animation", "label": "a"},
    {"action": "reload"},
    {"action": "slider_animation", "label": "a"},
])

cases.write()
