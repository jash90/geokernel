#!/usr/bin/env python3
"""Transformations of functions, curves and images, and inversions of
polygons, polylines, rays and vectors (AlgoMirror, AlgoTransformation,
GeoImage.mirror, rotate and translate).
"""

import struct
import zlib

from caselib import Cases, mv, num, pt, setn


def encoded(text):
    return "_" + text.encode().hex()


def raster():
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">2I5B", 12, 8, 8, 2, 0, 0, 0)
    pixels = (b"\0" + b"\x11\x77\x99" * 12) * 8
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(
        b"IDAT", zlib.compress(pixels)
    ) + chunk(b"IEND", b"")


asset = encoded("sample.png")
image_asset = f"$imageAsset({asset}, _{raster().hex()})"


def image(label, placement):
    return f"{label} = $image({asset}, 1, false, true, _, {placement})"


cases = Cases("transformleftovers")

# A function stays a function under a translation and a mirror in a point
# (getResultTemplate); under a mirror in a line, a rotation and the
# inversion it is the curve of its graph on its interval.
cases.case("function", [
    pt("A", 1, 2), pt("B", 3, 1), "u = Vector((1, 1))", "l = Line(A, B)",
    "f(x) = x^2 - 1", "g = Translate(f, u)", "h = Reflect(f, A)",
    "a = g(2)", "b = h(0)",
], [mv("A", 2, 3), mv("A", -1, 0)])
cases.case("function", [
    pt("A", 1, 2), pt("B", 3, 1), num("n", 2), "l = Line(A, B)", "c = Circle((0, 0), 3)",
    "f = Function(x^2 - 1, -1, n)", "g = Reflect(f, l)", "h = Rotate(f, 90°, A)",
    "k = Reflect(f, c)",
], [mv("B", 3, 3), setn("n", 1), mv("A", 0, 2)])

# A curve keeps its parameter interval under every transformation.
cases.case("curve", [
    pt("A", 1, 2), pt("B", 3, 1), "u = Vector((1, 1))", "l = Line(A, B)",
    "c = Circle((0, 0), 3)", "cu = Curve(cos(t), sin(t) + 1, t, 0, 3)",
    "d = Translate(cu, u)", "e = Reflect(cu, A)", "g = Reflect(cu, l)",
    "h = Rotate(cu, 90°, A)", "k = Reflect(cu, c)",
], [mv("A", 2, 0), mv("B", 4, 4)])

# The inversion makes a curve of a polygon and of a polyline and an arc of
# a ray; a vector is refused (not ConicMirrorable). The ray's points have
# no names: with named points the reference also names their images.
cases.case("inversion", [
    pt("A", 1, 0), pt("B", 2, 0), pt("C", 1, 1), pt("O", 0, 0), num("r", 3),
    "c = Circle(O, r)", "p = Polygon(A, B, C)", "q = PolyLine(A, B, C)",
    "s = Ray((1, 1), (2, 1))", "v = Vector((1, 1), (2, 1))",
    "p' = Reflect(p, c)", "q' = Reflect(q, c)", "s' = Reflect(s, c)",
], [mv("C", 2, 2), setn("r", 1), mv("O", 0, -1),
    {"action": "reject", "line": "v' = Reflect(v, c)"}])

# The corners of an image are mirrored, rotated and translated; a screen
# image keeps its place.
cases.case("image", [
    image_asset, pt("A", 2, 3), pt("B", 5, 3), pt("O", 0, 0), num("n", 90),
    "u = Vector((1, 1))", "l = Line(O, (1, 2))",
    image("im", f"world(false, false, point({encoded('A')}), point({encoded('B')}), _)"),
    image("fixed", "screen(12, 18)"),
    "a = Reflect(im, O)", "b = Reflect(im, l)", "c = Rotate(im, n°, A)",
    "d = Translate(im, u)", "e = Translate(fixed, u)", "f = Reflect(fixed, O)",
    "P = Corner(a, 1)", "Q = Corner(b, 3)", "R = Corner(c, 2)", "S = Corner(d, 4)",
    "T = Corner(e, 1)",
], [mv("A", 1, 2), setn("n", 30), mv("B", 4, 4), mv("O", 1, -1)])

# A ray through two named points: the reference also names the images of
# the points (GeoRay.createTransformedObject), which are not recorded; the
# arc runs through them to the centre of the mirror.
cases.case("inversion", [
    pt("P", 1, 1), pt("Q", 2, 1), pt("O", 0, 0), "c = Circle(O, 3)",
    "s = Ray(P, Q)", "s' = Reflect(s, c)",
], [mv("Q", 2, 3), mv("O", 0, -1), mv("P", -1, 2)])

# A centred image is translated by its centre (initTransformPointForCenter).
cases.case("image", [
    image_asset, pt("A", 2, 3),
    image("centered", f"world(true, false, point({encoded('A')}), _, _)"),
    "u = Vector((1, 2))", "d = Translate(centered, u)",
    "P = Corner(d, 1)", "Q = Corner(d, 3)", "R = Corner(d, 5)",
], [mv("A", -1, 2)])

# An implicit curve is mapped by substituting the inverse map into its
# polynomial (GeoImplicitCurve.translate, mirror, rotate, dilate).
cases.case("implicit", [
    pt("A", 1, 2), pt("B", 3, 1), "u = Vector((1, 1))", "l = Line(A, B)", num("n", 2),
    "m: x^3 + y^3 = 2", "k: x^2 y - y^3 + x = 1",
    "a = Translate(m, u)", "b = Reflect(m, A)", "d = Reflect(m, l)",
    "e = Rotate(m, 90°, A)", "g = Dilate(m, n, A)", "h = Rotate(k, 30°)",
    "q = Translate(k, u)",
], [mv("A", 2, 0), setn("n", -0.5), mv("B", -1, 4)])

# The inversion of an implicit curve substitutes the rational map in the
# reference's own order (GeoImplicitCurve.mirror(GeoConicND), plugInRatPoly)
# and prints the equation of the coefficients; the circle is at the origin
# and off it.
cases.case("implicit", [
    pt("O", 0, 0), num("r", 2), "c = Circle(O, r)", "k = Circle((5, 5), 2)",
    "m: x^4 + y^4 = 16", "w: x^3 - 3x + 1 = y^2", "e: x^2 y + y = 1",
    "a = Reflect(m, c)", "b = Reflect(w, c)", "d = Reflect(w, k)", "g = Reflect(e, k)",
], [mv("O", 1, -1), setn("r", 3), mv("O", 0.5, 0.25)])

cases.write()
