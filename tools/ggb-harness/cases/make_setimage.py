"""GGBScript: `SetImage`, which fills an object with a picture.

The step `look` records the fill type, the opacity and the name of the picture.
"""

import struct
import zlib

from caselib import Cases
from scriptlib import click, look, run, script

UNDO = {"action": "undo"}
REDO = {"action": "redo"}
RELOAD = {"action": "reload"}


def encoded(text):
    return "_" + text.encode().hex()


def raster(width, height, color):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">2I5B", width, height, 8, 2, 0, 0, 0)
    pixels = (b"\0" + color * width) * height
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(
        b"IDAT", zlib.compress(pixels)
    ) + chunk(b"IEND", b"")


def asset(name, *shape):
    return f"$imageAsset({encoded(name)}, _{raster(*shape).hex()})"


def image(label, name, x):
    return f"{label} = $image({encoded(name)}, 1, false, true, _, screen({x}, 40))"


PICTURES = [
    asset("first.png", 12, 8, b"\x11\x77\x99"),
    asset("second.png", 5, 7, b"\xaa\x20\x10"),
    image("pic", "first.png", 10),
    image("pic2", "second.png", 60),
]

OBJECTS = PICTURES + [
    "A = (1, 2)",
    "B = (4, 6)",
    "C = (5, 0)",
    "a = Slider(0, 10)",
    "q = Polygon({A, B, C})",
    "k = Circle(A, B)",
    "el = Ellipse(A, B, C)",
    "arc = CircularArc(A, B, C)",
    "se = CircularSector(A, B, C)",
    "w = Angle(B, A, C)",
    "c = Curve(cos(u), sin(u), u, 0, 3)",
    "pl = PolyLine({A, B, C})",
    "s = Segment(A, B)",
    "g = Line(A, B)",
    "f(x) = x^2",
    "d: x + y > 0",
    "h(x, y) = x + y",
    "t = \"text\"",
    "b = true",
    "n = a + 1",
    "ig = Integral(f, 0, 1)",
    "u = UpperSum(f, 0, 1, 4)",
    "m = Slope(g)",
    "v = Vector(A, B)",
    "M = {1, 2}",
    "N = {k, q}",
    "L = Dilate({k, q}, 1)",
    "bt = Button(\"go\")",
    "T = Turtle()",
]

cases = Cases("setimage")

FIELDS = ("fill_type", "fill_image", "alpha")

# == an image object
cases.case("polygon", OBJECTS, [
    script("A", "click", "SetImage(q, pic)"),
    look("q", *FIELDS),
    click("A"),
    look("q", *FIELDS),
    run("SetImage(q, pic2)"),
    look("q", *FIELDS),
    UNDO,
    look("q", *FIELDS),
    REDO,
    look("q", *FIELDS),
    RELOAD,
    look("q", *FIELDS),
    run("SetFilling(q, 0.5)"),
    look("q", *FIELDS),
    run("SetColor(q, \"Red\")"),
    look("q", *FIELDS),
])

KINDS = ["k", "el", "arc", "se", "w", "c", "L", "bt", "T", "d"]
cases.case("kinds", OBJECTS,
           [step for label in KINDS for step in (
               look(label, "fillable", "fill_type"),
               run(f"SetImage({label}, pic)"),
               # the default opacity of an inequality is another matter
               look(label, *(FIELDS if label != "d" else FIELDS[:2])),
           )] + [RELOAD] + [look(label, "fill_type", "fill_image") for label in KINDS])

cases.case("picture", OBJECTS, [
    look("pic", "fill_type", "fill_image"),
    run("SetImage(pic, pic2)"),
    look("pic", "fill_type", "fill_image"),
    UNDO,
    look("pic", "fill_type", "fill_image"),
    REDO,
    look("pic", "fill_type", "fill_image"),
])

# == what cannot be filled
cases.case("errors", OBJECTS,
           [step for label in ["A", "s", "g", "pl", "f", "t", "b", "n", "ig", "u", "m", "v",
                               "M", "N", "a", "h"] for step in (
               look(label, "fillable"),
               run(f"SetImage({label}, pic)"),
           )] + [
               look("ig", "fill_type", "fill_image"),
               look("u", "fill_type", "fill_image"),
               look("m", "fill_type", "fill_image"),
               run("SetImage(q, A)"),
               run("SetImage(q, 3)"),
               run("SetImage(q, q)"),
               look("q", *FIELDS),
               run("SetImage()"),
               run("SetImage(q)"),
               run("SetImage(q, pic, pic2)"),
               run("SetImage(Missing1, pic)"),
               run("SetImage(q, Missing1)"),
           ])

# == which numbers are drawn
NUMBERS = [
    "ni = NIntegral(f, 0, 1)",
    "ib = IntegralBetween(f, p, 0, 1)",
    "it = Integral(f, 0, 1, false)",
    "lo = LowerSum(f, 0, 1, 4)",
    "le = LeftSum(f, 0, 1, 4)",
    "tr = TrapezoidalSum(f, 0, 1, 4)",
    "re = RectangleSum(f, 0, 1, 4, 0.5)",
    "bo = BoxPlot(0, 1, {1, 2, 3, 4, 5})",
    "ba = BarChart({1, 2}, {3, 4})",
    "hi = Histogram({0, 1, 2}, {3, 4})",
    "ar = Area(q)",
    "du = ig + 0",
    "vt = Integral(f)",
]
cases.case("numbers", OBJECTS + ["p(x) = x"] + NUMBERS, [
    step for label in ["ni", "ib", "it", "lo", "le", "tr", "re", "bo", "ba", "hi", "ar",
                       "du", "vt"] for step in (
        look(label, "fillable"),
        run(f"SetImage({label}, pic)"),
        look(label, "fill_type", "fill_image"),
    )])

# The harness has no pictures of the application, so a text is recorded only
# where the object cannot be filled.
cases.case("text", OBJECTS, [
    run("SetImage(s, \"pause\")"),
    run("SetImage(A, t)"),
])

cases.write()
