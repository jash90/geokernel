"""Corners of a raster after a chain of projective transformations."""

from pathlib import Path

from caselib import Cases, mv


cases = Cases("imagechains")
raster = Path(__file__).with_name("editor_tools") / "fixture.png"
script = [
    f"$imageAsset(_666978747572652e706e67, _{raster.read_bytes().hex()})",
    "A = (1, 2)",
    "B = (4, 2)",
    "D = (1, 5)",
    "im = $image(_666978747572652e706e67, 1, false, true, _, "
    "world(false, false, point(_41), point(_42), point(_44)))",
    "m = {{1, 0, 1}, {0, 1, 2}, {0, 0, 1}}",
]
source = "im"
for depth in range(1, 257):
    label = f"im_{{{depth}}}"
    script.append(f"{label} = ApplyMatrix(m, {source})")
    source = label
corners = []
for depth in (32, 33, 64, 128, 256):
    label = f"P_{{{depth}}}"
    script.append(f"{label} = Corner(im_{{{depth}}}, 1)")
    corners.append(label)
cases.case("matrix", script, [mv("A", 2, 1)])
cases.cases[-1]["observe"] = corners
cases.write()
