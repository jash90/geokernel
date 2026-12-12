#!/usr/bin/env python3
"""Vertex of a raster image, whose anchors are points."""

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

cases = Cases("imagevertex")
# CommandsTest.cmdVertex on an image, with movable anchors and an editable index.
cases.case("anchors", [
    image_asset, pt("A", 2, 3), pt("B", 5, 3), pt("D", 1, 5), num("n", 1),
    f"im = $image({asset}, 1, false, true, _, "
    f"world(false, false, point({encoded('A')}), point({encoded('B')}), point({encoded('D')})))",
    "P = Vertex(im, n)",
], [setn("n", 2), mv("B", 2, 3), setn("n", 3), mv("B", 5, 5), setn("n", 4)])
cases.write()
