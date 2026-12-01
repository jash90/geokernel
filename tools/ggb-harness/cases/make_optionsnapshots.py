"""The files of crates/geo-golden/tests/options: documents with other default
styles and options than the program's, and the lines run in them. After this
script `linux-x86_64.sh options-snapshot crates/geo-golden/tests/options` writes
what the reference makes of them.
"""

import pathlib
import re
import zipfile

repo = pathlib.Path(__file__).resolve().parents[3]
target = repo / "crates/geo-golden/tests/options"

with zipfile.ZipFile(repo / "golden/ggb/casview/casview-rows-001.ggb") as source:
    document = source.read("geogebra.xml").decode()
    factory = source.read("geogebra_defaults2d.xml").decode()
document = re.sub(r"<cascell>.*?</cascell>\n?", "", document, flags=re.S)

LINES = [
    "A = (1, 2)",
    "B = (3, 4)",
    "s = Segment(A, B)",
    "l = Line(A, B)",
    "c = Circle(A, B)",
    "P = Point(c)",
    "M = Midpoint(A, B)",
    "f(x) = x^2",
    "g(x) = x^3",
    "h(x) = sin(x)",
    "q(x) = 2x",
    "z_1 = 1 + i",
    "t = Polygon((0, 0), (5, 0), (0, 3))",
    "N = PointIn(t)",
    "n = 2",
    "ineq: x + y > 1",
    "d: x^2 + y^2 = 4",
    "L = {1, 2}",
    "\"txt\"",
    "u = Vector(A, B)",
    "r = Ray(A, B)",
    "cu = Curve(w, w^2, w, 0, 1)",
    "al = Angle((1, 0), (0, 0), (0, 1))",
    "W = CircularSector(A, B, (0, 3))",
    "pl = PolyLine(A, B, (0, 3))",
    "b = true",
    "lo = Locus(Midpoint(A, P), P)",
    "mv(x, y) = x y",
]


def write(name, defaults, labeling, lines=LINES, xml=document):
    xml = re.sub(r'<labelingStyle val="\d"/>', f'<labelingStyle val="{labeling}"/>', xml)
    with zipfile.ZipFile(target / f"{name}.ggb", "w", zipfile.ZIP_DEFLATED) as out:
        for entry, text in (("geogebra.xml", xml), ("geogebra_defaults2d.xml", defaults)):
            out.writestr(zipfile.ZipInfo(entry), text)
    (target / f"{name}.txt").write_text("".join(f"{line}\n" for line in lines))


def edit(defaults, kind, old, new, regex=False):
    start = defaults.index(f'default="{kind}"')
    end = defaults.index("</element>", start)
    part = defaults[start:end]
    changed = re.sub(old, new, part) if regex else part.replace(old, new)
    assert changed != part, (kind, old)
    return defaults[:start] + changed + defaults[end:]


changed = factory
for kind in (10, 11, 12, 13, 14, 20, 21, 23, 25, 30, 40, 41, 52, 60, 65, 70, 80, 100, 120, 130):
    changed = edit(
        changed, kind, r'<objColor r="\d+" g="\d+" b="\d+"',
        f'<objColor r="{kind}" g="1" b="2"', regex=True)
changed = edit(changed, 60, 'autocolor val="true"', 'autocolor val="false"')
changed = edit(changed, 21, 'thickness="5"', 'thickness="9"')
changed = edit(changed, 40, 'opacity="178"', 'opacity="90"')
changed = edit(changed, 20, 'labelMode val="4"', 'labelMode val="1"')
changed = edit(changed, 10, 'pointSize val="5"', 'pointSize val="8"')
changed = edit(changed, 70, 'label="false"', 'label="true"')
changed = edit(changed, 70, 'thickness="5"', 'thickness="3"')
layered = edit(factory, 10, '<layer val="0"/>', '<layer val="3"/>')

for labeling in range(5):
    write(f"factory-{labeling}", factory, labeling)
    write(f"changed-{labeling}", changed, labeling)
write("layered", layered, 4)

# == options

VIEW = """<euclidianView>
	<viewNumber viewNo="1"/>
	<size width="800" height="600"/>
	<coordSystem xZero="215" yZero="315" scale="50" yscale="50"/>
	<evSettings axes="true" grid="true" gridIsBold="true" pointCapturing="2" rightAngleStyle="3" checkboxSize="13" gridType="1" lockedAxesRatio="2.0"/>
	<bgColor r="250" g="240" b="230"/>
	<axesColor r="200" g="0" b="0"/>
	<gridColor r="0" g="150" b="0"/>
	<lineStyle axes="3" grid="10"/>
	<labelStyle axes="1" serif="true"/>
	<axis id="0" show="true" label="$t$" unitLabel="°" tickStyle="0" showNumbers="true" tickDistance="2" tickExpression="2" axisCross="1.5" positiveAxis="true"/>
	<axis id="1" show="false" label="y" unitLabel="cm" tickStyle="2" showNumbers="false" axisCrossEdge="true" selectionAllowed="false"/>
	<grid distX="2" distY="3" distTheta="0.5235987755982988"/>
</euclidianView>"""
KERNEL = """<kernel>
	<continuous val="true"/>
	<usePathAndRegionParameters val="false"/>
	<significantfigures val="5"/>
	<angleUnit val="radiant"/>
	<algebraStyle val="3" spreadsheet="1"/>
	<coordStyle val="1"/>
</kernel>"""
GUI = """<gui>
	<window width="1000" height="700"/>
	<labelingStyle val="3"/>
	<font size="18"/>
</gui>"""
ALGEBRA = """<algebraView>
	<mode val="3"/>
	<auxiliary show="true"/>
	<collapsed val="0,2"/>
</algebraView>"""

options = document
for tag, block in (("euclidianView", VIEW), ("kernel", KERNEL), ("gui", GUI), ("algebraView", ALGEBRA)):
    options, count = re.subn(rf"<{tag}>.*?</{tag}>", lambda _: block, options, count=1, flags=re.S)
    assert count == 1, tag
write("options", factory, 3, [], options)

# == the scripting flags a document brings along and the reference writes back
for name, flags in (("scripting-0", 'blocked="true" disabled="false"'), ("scripting-1", 'blocked="false" disabled="true"')):
    scripting, count = re.subn(r"<scripting [^>]*/>", f"<scripting {flags}/>", document)
    assert count == 1, name
    write(name, factory, 3, [], scripting)
