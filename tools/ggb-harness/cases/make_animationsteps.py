"""Animation steps: every animated object makes one step per frame at a fixed
frame rate (the four types, speeds, random sliders, points on paths, angles,
the order of several animated objects and degenerate intervals).
"""

from caselib import Cases, mv, setn

cases = Cases("animationsteps")

TURN = 6.283185307179586  # 360 degrees in radians


def anim(label, **fields):
    """Sets animation properties of an object, as its properties dialog does."""
    step = {"action": "animation", "label": label}
    step.update(fields)
    return step


def frames(n, fps=None):
    """Runs `n` frames at `fps` (30, the highest rate, by default)."""
    step = {"action": "animate", "frames": n}
    if fps is not None:
        step["fps"] = fps
    return step


def bounds(label, min, max):
    return {"action": "set_slider_bounds", "label": label, "min": float(min), "max": float(max)}


# == the four types (0 oscillating, 1 increasing, 2 decreasing, 3 increasing once)

cases.topic("types")

# Back and forth: up to the upper turn, down to the lower turn.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=0, playing=True), frames(298), frames(4), frames(294), frames(6),
])

# Up, jumping back to the lower end.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=1, playing=True), frames(298), frames(4), frames(1),
])

# Down from the lower end: the first step wraps to the top.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=2, playing=True), frames(1), frames(150), frames(147), frames(4),
])

# Up once from a value set by hand: it stops at the upper end.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    setn("a", 9.5), anim("a", type=3, playing=True), frames(10), frames(5),
])

# Up once with a negative speed: it stops at the lower end.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    setn("a", 0.5), anim("a", type=3, speed="-1", playing=True), frames(20), frames(3),
])

# A code the reference does not know is kept and runs like oscillating with
# direction up; setting a type gives the decreasing one direction down.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=7, playing=True), frames(2), anim("a", type=2), frames(2),
    anim("a", type=5), frames(2), anim("a", type=250), frames(2),
])

# Oscillating from the upper end and from the middle.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    setn("a", 10), anim("a", type=0, playing=True), frames(3), setn("a", 5.5), frames(3),
])

# Pausing and playing again: a number goes on from its value.
cases.case("types", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=1, playing=True), frames(100), anim("a", playing=False), setn("a", 7.3),
    anim("a", playing=True), frames(3),
])

# == the speed

cases.topic("speed")

# Beyond 100 it is cut to 100, a negative speed runs down, an undefined one is 0.
cases.case("speed", ["a = Slider(0, 10)", "b = 2 a", "c = 0 / 0", "d = 3 c"], [
    anim("a", speed="150", playing=True), frames(2), frames(1), anim("a", speed="-2"), frames(3),
    anim("a", speed="c"), frames(3), anim("a", speed="0.5"), frames(3),
])

# A number object or an expression is read on every step.
cases.case("speed", ["a = Slider(0, 10)", "b = Slider(0, 2)", "d = b + 1", "e = 2 a"], [
    anim("a", speed="b", playing=True), frames(3), setn("b", 1), frames(3), setn("b", 2), frames(3),
    anim("a", speed="d"), frames(2), setn("b", 0.25), frames(2),
])

# The speed number redefined: the animation takes the new object.
cases.case("speed", ["a = Slider(0, 10)", "b = Slider(0, 2)", "d = b + 1"], [
    anim("a", speed="d", playing=True), frames(2), {"action": "redefine", "line": "b = 0.5"},
    frames(3),
])

# == random sliders

cases.topic("random")

# The accumulator jumps once the step is passed; the values come from the seed.
cases.case("random", ["a = Slider(0, 10, 1)", "b = 3 a"], [
    anim("a", random=True, seed=1, playing=True), frames(30), frames(1), frames(29), frames(1),
    frames(60),
])

# Two random sliders: the one started last draws first; restarting a slider
# makes it the last started.
cases.case("random", ["a = Slider(0, 10, 1)", "b = Slider(0, 10, 1)"], [
    anim("a", random=True, seed=3, playing=True), anim("b", random=True, playing=True), frames(31),
    anim("a", playing=False), anim("a", playing=True), frames(30), frames(1),
])

# The automatic increment gives the number of values the slider can take.
cases.case("random", ["a = Slider(0, 10)", "b = 3 a"], [
    anim("a", random=True, seed=5, playing=True), frames(31), frames(1),
])

# A random slider of type increasing once and one with a speed of 2.
cases.case("random", ["a = Slider(0, 10, 2)", "b = Slider(0, 10, 1)"], [
    anim("a", random=True, seed=7, playing=True), anim("b", random=True, speed="2", playing=True),
    frames(16), frames(15), frames(1),
])

# == points on paths

cases.topic("points")

# A point on a circle makes one turn in ten seconds; `Point(c)` starts
# increasing. The parameter, the coordinates and a dependent follow.
cases.case("points", ["M = (1, 0)", "A = (2, 0)", "c = Circle(M, A)", "P = Point(c)",
                      "q = PathParameter(P)", "u = x(P)", "v = y(P)", "R = P + (0, 1)"], [
    anim("P", playing=True), frames(75), frames(75), frames(150), frames(1),
])

# Oscillating, then increasing once from where it was: a point keeps its
# animation position while it is paused.
cases.case("points", ["M = (1, 0)", "A = (2, 0)", "c = Circle(M, A)", "P = Point(c)",
                      "q = PathParameter(P)"], [
    anim("P", type=0, playing=True), frames(295), frames(5), frames(290), frames(10),
    anim("P", playing=False), anim("P", type=3, speed="2", playing=True), frames(160),
])

# Decreasing, a speed of 3 and a negative speed.
cases.case("points", ["M = (1, 0)", "A = (2, 0)", "c = Circle(M, A)", "P = Point(c)",
                      "q = PathParameter(P)"], [
    anim("P", type=2, playing=True), frames(1), frames(20), anim("P", speed="3"), frames(10),
    anim("P", type=1, speed="-0.5"), frames(10),
])

# A segment and a line: the segment wraps at its ends, the line maps 0 to 1
# onto its endless parameter.
cases.case("points", ["A = (0, 0)", "B = (4, 3)", "s = Segment(A, B)", "Q = Point(s)",
                      "t = PathParameter(Q)", "l = Line(A, B)", "R = Point(l)", "w = PathParameter(R)"], [
    anim("Q", playing=True), anim("R", playing=True), frames(100), frames(200), frames(1),
    frames(100),
])

# A drag while the point animates: it goes on from the dragged position.
cases.case("points", ["M = (1, 0)", "A = (2, 0)", "c = Circle(M, A)", "P = Point(c)",
                      "q = PathParameter(P)"], [
    anim("P", playing=True), frames(10), mv("P", 1, 2), frames(10), mv("P", -2, 0), frames(10),
])

# `Point(c, u)` cannot be moved by the pointer, so it cannot animate.
cases.case("points", ["M = (1, 0)", "A = (2, 0)", "c = Circle(M, A)", "u = 0.3", "S = Point(c, u)",
                      "q = PathParameter(S)"], [
    anim("S", playing=True), frames(5),
])

# A point on a polygon side and on a conic that is not a circle.
cases.case("points", ["A = (0, 0)", "B = (4, 0)", "C = (2, 3)", "p = Polygon(A, B, C)", "Q = Point(p)",
                      "t = PathParameter(Q)", "E = (0, 0)", "F = (3, 0)", "k = Ellipse(E, F, 5)",
                      "R = Point(k)", "w = PathParameter(R)"], [
    anim("Q", playing=True), anim("R", playing=True), frames(100), frames(50),
])

# The speed of a point is a slider.
cases.case("points", ["M = (1, 0)", "A = (2, 0)", "c = Circle(M, A)", "P = Point(c)",
                      "q = PathParameter(P)", "b = Slider(0, 4)"], [
    anim("P", speed="b", playing=True), frames(3), setn("b", 3), frames(10), frames(85),
])

# == angles

cases.topic("angles")

# A free angle with an interval animates with the automatic increment of an
# angle (a whole number of degrees).
cases.case("angles", ["r = 45°", "s = r + 10°", "t = 2 r"], [
    bounds("r", 0, TURN), anim("r", playing=True), frames(10), frames(100), frames(200),
])

# Past a full turn the value wraps: the angle slider falls back to its lower
# end while the position goes on.
cases.case("angles", ["r = 45°", "s = r + 10°"], [
    bounds("r", 300 * TURN / 360, 400 * TURN / 360), anim("r", type=1, playing=True), frames(178),
    frames(3), frames(60), frames(60),
])

# A fixed increment, increasing once and decreasing.
cases.case("angles", ["r = 45°", "s = r + 10°"], [
    bounds("r", 0, TURN), anim("r", step="0.05", playing=True), frames(5),
    anim("r", type=3, speed="10", playing=True), frames(20), anim("r", type=2, playing=True),
    frames(5),
])

# An undefined increment makes it automatic for an angle too: 2, 5 or 10
# times a power of ten above a quarter of a percent of the width in degrees.
cases.case("angles", ["r = 45°", "s = r + 10°"], [
    bounds("r", 0, TURN * 200 / 360), anim("r", step="0 / 0", playing=True), frames(10),
    bounds("r", 0, TURN * 2), anim("r", type=1, playing=True), frames(10), frames(120),
])

# == the order of several animated objects

cases.topic("order")

# The last started slider steps first and reads the speed object after the
# other slider's step; restarting a slider makes it the last started.
cases.case("order", ["a = Slider(0, 10)", "b = Slider(0, 10)"], [
    anim("a", speed="b", playing=True), anim("b", speed="0.1", playing=True), frames(50),
    anim("a", playing=False), anim("a", playing=True), frames(50),
])

# == the frame rate

cases.topic("framerate")

# The same frames at 6, 15 and 30 per second.
cases.case("framerate", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=1, playing=True), frames(10, 6), frames(10, 15), frames(10), frames(10, 6),
])

# == undefined and degenerate intervals

cases.topic("degenerate")

# An interval of width 0: nothing moves. A reversed interval makes the slider
# undefined until the first frame.
cases.case("degenerate", ["a = Slider(0, 10)", "b = 2 a"], [
    anim("a", type=1, playing=True), bounds("a", 3, 3), frames(5), bounds("a", 5, 1), frames(3),
    bounds("a", 0, 10), frames(3),
])

# Width 0 with the other types and a random slider.
cases.case("degenerate", ["a = Slider(0, 10, 1)", "b = 2 a"], [
    bounds("a", 3, 3), anim("a", type=0, playing=True), frames(3), anim("a", type=3, playing=True),
    frames(3), anim("a", random=True, seed=9, type=1, playing=True), frames(40),
])

# An animating slider whose interval gets a width again goes on from its value.
cases.topic("locus")

# A locus on an animated slider is recomputed in every frame.
cases.case("locus", ["a = Slider(0, 3)", "A = (a, 0)", "B = (0, a)", "M = Midpoint(A, B)",
                     "loc = Locus(M, a)"], [
    anim("a", type=1, playing=True), frames(37), frames(50),
])

cases.write()
