"""The files of crates/geo-golden/tests/layout: perspectives with other bars
than the program's, and preferences. After this script
`linux-x86_64.sh window crates/geo-golden/tests/layout` writes what the
reference reads of them.
"""

import pathlib

repo = pathlib.Path(__file__).resolve().parents[3]
target = repo / "crates/geo-golden/tests/layout"

HEAD = '<geogebra format="5.0" version="5.0.507.0" app="classic" platform="d">'
VIEWS = (
    '<panes><pane location="" divider="0.25" orientation="1"/></panes>'
    '<views><view id="1" visible="true" inframe="false" stylebar="false" location="1" '
    'size="500" window="100,100,600,400"/>'
    '<view id="2" visible="true" inframe="false" stylebar="false" location="3" '
    'size="200" window="100,100,600,400"/></views>'
)
TOOLBAR = '<toolbar show="true" items="0 1 | 2" position="1" help="true"/>'
INPUT = '<input show="true" cmd="true" top="algebra"/>'
DOCK = '<dockBar show="true" east="true"/>'


def write(name, gui, rest=""):
    text = f"{HEAD}\n<gui>{gui}</gui>\n{rest}<construction/>\n</geogebra>\n"
    (target / f"{name}.xml").write_text(text)


def bars(name, *tags):
    write(
        name,
        f'<perspectives><perspective id="tmp">{VIEWS}{"".join(tags)}'
        "</perspective></perspectives>",
    )


def settings(name, tag):
    """As preferences are: a perspective and the settings beside it."""
    write(
        name,
        f'<perspectives><perspective id="tmp">{VIEWS}{TOOLBAR}{INPUT}{DOCK}'
        f"</perspective></perspectives>{tag}",
    )


bars("bars-default", TOOLBAR, INPUT, DOCK)
bars(
    "bars-changed",
    '<toolbar show="false" items="0 1 | 2" position="3" help="false"/>',
    '<input show="false" cmd="false" top="false"/>',
    '<dockBar show="false" east="false"/>',
)
bars(
    "bars-south",
    '<toolbar show="true" items="0 1 | 2" position="5" help="true"/>',
    '<input show="true" cmd="true" top="true"/>',
    '<dockBar show="true" east="false"/>',
)
bars("bars-west", '<toolbar show="true" items="0 1" position="7" help="true"/>', INPUT, DOCK)
bars("bars-absent")
bars("toolbar-absent", INPUT, DOCK)
bars("input-absent", TOOLBAR, DOCK)
bars("dock-absent", TOOLBAR, INPUT)
for name, tag in {
    "show-absent": '<toolbar items="0 1" position="3" help="true"/>',
    "show-odd": '<toolbar show="TRUE" items="0 1" position="3" help="true"/>',
    "show-empty": '<toolbar show="" items="0 1" position="3" help="true"/>',
    "items-absent": '<toolbar show="true" position="3" help="true"/>',
    "items-empty": '<toolbar show="true" items="" position="3" help="true"/>',
    "position-absent": '<toolbar show="true" items="0 1" help="false"/>',
    "position-odd": '<toolbar show="true" items="0 1" position="9" help="true"/>',
    "position-text": '<toolbar show="true" items="0 1" position="east" help="true"/>',
    "help-absent": '<toolbar show="true" items="0 1" position="3"/>',
    "help-odd": '<toolbar show="true" items="0 1" position="3" help="0"/>',
}.items():
    bars(f"toolbar-{name}", tag, INPUT, DOCK)
for name, tag in {
    "show-absent": '<input cmd="false" top="true"/>',
    "show-odd": '<input show="0" cmd="false" top="true"/>',
    "cmd-absent": '<input show="false" top="true"/>',
    "cmd-odd": '<input show="false" cmd="" top="true"/>',
    "top-absent": '<input show="false" cmd="false"/>',
    "top-odd": '<input show="true" cmd="true" top="TRUE"/>',
}.items():
    bars(f"input-{name}", TOOLBAR, tag, DOCK)
for name, tag in {
    "show-absent": '<dockBar east="false"/>',
    "show-odd": '<dockBar show="FALSE" east="false"/>',
    "east-absent": '<dockBar show="false"/>',
    "east-odd": '<dockBar show="true" east="0"/>',
}.items():
    bars(f"dock-{name}", TOOLBAR, INPUT, tag)

settings("settings-default", '<settings ignoreDocument="false" showTitleBar="true" allowStyleBar="true"/>')
settings("settings-changed", '<settings ignoreDocument="true" showTitleBar="false" allowStyleBar="false"/>')
settings("settings-style-absent", '<settings ignoreDocument="true" showTitleBar="false"/>')
settings("settings-title-absent", '<settings ignoreDocument="true" allowStyleBar="false"/>')
settings("settings-ignore-absent", '<settings showTitleBar="false" allowStyleBar="false"/>')
settings("settings-odd", '<settings ignoreDocument="" showTitleBar="0" allowStyleBar="FALSE"/>')

for name, tags in {
    "default": '<menuFont size="-1"/><tooltipSettings language="" timeout="0"/>',
    "changed": '<menuFont size="18"/><tooltipSettings language="pl" timeout="5"/>',
    "between": '<menuFont size="13"/><tooltipSettings timeout="4"/>',
    "beyond": '<menuFont size="100"/><tooltipSettings language="xx" timeout="100"/>',
    "zero": '<menuFont size="0"/><tooltipSettings language="de" timeout="-1"/>',
    "odd": '<menuFont size="big"/><tooltipSettings language="" timeout="off"/>',
    "absent": "<menuFont/><tooltipSettings/>",
}.items():
    write(f"program-{name}", tags)

for name, tags in {
    "default": '<consProtColumns col0="true" col1="true" col2="false" col3="true" col4="false" '
    'col5="true" col6="true"/>'
    '<consProtocol useColors="true" addIcons="false" showOnlyBreakpoints="false"/>',
    "changed": '<consProtColumns col0="true" col1="false" col2="true" col3="false" col4="true" '
    'col5="true" col6="false"/>'
    '<consProtocol useColors="false" addIcons="true" showOnlyBreakpoints="true"/>'
    '<consProtNavigationBar id="1 16" playButton="false" playDelay="5.0" protButton="false" '
    'consStep="0"/>',
    "old-bar": '<consProtNavigationBar show="true" playButton="true" playDelay="1.5" '
    'protButton="true"/>',
    "sheet-bar": '<consProtNavigationBar id="4 16" playButton="true" playDelay="2.0" '
    'protButton="true"/>',
    "old-bar-off": '<consProtNavigationBar show="false" playButton="true" playDelay="1.5" '
    'protButton="true"/>',
}.items():
    write(f"protocol-{name}", tags)

for name, tag in {
    "default": '<keyboard width="400" height="235" opacity="0.7" show="false"/>',
    "changed": '<keyboard width="600" height="300" opacity="0.4" language="de" show="true"/>',
    "odd": '<keyboard width="wide" height="300" opacity="0.4" language="xx" show="1"/>',
}.items():
    write(f"keyboard-{name}", "", f"{tag}\n")

for name, value in {
    "absent": "",
    "automatic": ' allowToolTips="0"',
    "on": ' allowToolTips="1"',
    "off": ' allowToolTips="2"',
    "odd": ' allowToolTips="yes"',
}.items():
    write(f"tooltips-{name}", "", f"<euclidianView><evSettings{value}/></euclidianView>\n")

for name, value in {
    "default": 'val="3" spreadsheet="0"',
    "changed": 'val="3" spreadsheet="2"',
    "description": 'val="0" spreadsheet="1"',
    "both": 'val="2" spreadsheet="3"',
    "linear": 'val="2" spreadsheet="4"',
    "absent": 'val="2"',
    "absent-both": 'val="3"',
    "unknown": 'val="1" spreadsheet="9"',
    "negative": 'val="1" spreadsheet="-1"',
    "odd": 'val="1" spreadsheet="two"',
}.items():
    write(f"cells-{name}", "", f"<kernel><algebraStyle {value}/></kernel>\n")
