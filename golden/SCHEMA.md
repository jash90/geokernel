# Golden data format

Golden data records what GeoGebra computes for a script of commands and a
sequence of moves. The Rust tests replay the same script and moves on
`geo-kernel` and compare the results. No Java is needed to run the tests.

Golden values come only from running GeoGebra through `tools/ggb-harness`.
They are never written by hand and never produced by `geo-kernel` itself.
GeoGebra runs with its *continuity* setting off, which is the default of a
new construction. Some algorithms still carry state between steps. For
example, common tangents remember the order of the points of contact.
On XML reload or undo a formerly hidden line can get the next free line
name. Record the full sequence and all live labels for such cases.
The file `crates/geo-golden/tests/fixtures/format-sample.json` is a
hand-written sample of the format. It is not golden data.

## File

One JSON object per file, stored under `golden/<group>/`.

```json
{
  "schema": 4,
  "generator": "ggb-harness",
  "upstream_commit": "112919f2d450ec7430a5cd3b65dba226fdc43b74",
  "cases": []
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `schema` | integer | `1` stores angles as numbers. `2` records the angle type explicitly. `3` also records an infinite number as such. `4` also records the sign of an infinite sample (see "Signed samples" below). `5` also records an infinite line coefficient. |
| `generator` | string | `ggb-harness` for golden data, `format-sample` for the fixture. |
| `upstream_commit` | string or null | Full GeoGebra commit the values were recorded from. `null` only in the fixture. |
| `cases` | array of Case | See below. |

### Two Desktop CAS configurations

The `parsefunctions` recordings for `fractionalPart` cover both the
Desktop without a CAS and the Desktop with its native Giac. For topics
whose outputs differ, the second files are under
`crates/geo-golden/tests/fixtures/giac/parsefunctions/`. Both files
must parse and describe the same scripts, actions and arguments. Only
the snapshots and the outcome fields of `run` (`reported` and
`message`) may vary. Each replay uses the file for its active backend.
A paired case counts once in the corpus. The comparison includes live
labels such as the free number made by an indefinite integral.

## Case

```json
{
  "id": "geometry-0001",
  "group": "geometry",
  "script": ["A = (0, 0)", "B = (6, 0)", "M = Midpoint(A, B)"],
  "steps": [
    { "action": "initial" },
    { "action": "move", "label": "A", "x": 2.0, "y": 2.0 }
  ],
  "snapshots": [
    { "A": { "type": "point", "defined": true, "x": 0.0, "y": 0.0 } },
    { "A": { "type": "point", "defined": true, "x": 2.0, "y": 2.0 } }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | Unique within the whole `golden/` tree. |
| `group` | string | Command group, equal to the directory name. |
| `script` | array of string | Input-bar lines with English command names, run in order. A definition uses `label = definition`, or `label: definition` for an equation or inequality, so every object has an explicit label. |
| `view` (optional) | array of six numbers | Initial sampling window, in the order xmin, xmax, ymin, ymax, x scale, y scale. Scales are in pixels per world unit. |
| `steps` | array of Step | The first step is always `initial`. |
| `snapshots` | array of Snapshot | Same length as `steps`. `snapshots[i]` is the state after `steps[i]`. |

### CAS rows

Cases of group `cascell` and CAS-view command cases of group `cas` use
the initial script and snapshot to set up any
construction objects that the row reads. They have exactly one step and a
`cascell` object with three strings.

| Field | Meaning |
| --- | --- |
| `input` | The original text entered in the CAS view. |
| `output` | `GeoCasCell.getOutput` with the default template after Evaluate. |
| `latex` | `GeoCasCell.getLaTeXOutput`, including its bold wrapper. |

The Linux x86_64 harness uses native Giac and records both strings. The
comparator requires exact string equality for each. Construction snapshots
retain their usual comparison rules.

### CAS view interactions

Group `casview` uses the same initial construction step and adds a nonempty
`casview` array. Each entry has an `action` and a one-based `row`
number before the action. Evaluate appends a row. Evaluate, edit and
`static_edit` take the typed `input` string. The reference input controller
handles `static_edit` and `enter` on the blank row. Delete may remove
dependent rows. `undo` and `redo` restore reference checkpoints. `load`
opens saved cells from the `xml` field, optionally repeated `repeat` times.
`visibility` records the docking XML in `view_xml` for the requested
`visible` flag. Document-wide actions use row 1.

After each action, `rows` lists every committed CAS cell in display order.
The empty editor below the last row is outside the recording.

| Row field | Meaning |
| --- | --- |
| `input` | The cell's input after GeoGebra updates row references. |
| `output` | The printed result, including `?` for an undefined result. |
| `latex` | The rendered expression from `GeoCasCell.getLaTeXOutput`. |
| `number` (optional) | A finite scalar when the output is a plain decimal, integer or fraction. |

Row count and order must agree. The input, printed output and LaTeX strings
must match exactly. When a number is recorded, the exact result also has to
agree numerically within `1e-9 * max(1, |expected|, |actual|)`. For a row
that exceeds the evaluation limits, compare the number in the saved
display instead. The Linux x86_64 harness records these cases with native Giac.

## Step

| `action` | Other fields | Meaning |
| --- | --- | --- |
| `initial` | none | The state right after the script has run. |
| `move` | `label`, `x`, `y` | Move the free point `label` to `(x, y)`, or set the free vector `label` to `(x, y)`. A point made by `Point(path)` moves too: GeoGebra puts it at the point of its path closest to `(x, y)` (`GeoPoint.setCoords` with `Path.pointChanged`) and keeps its path parameter. |
| `set_number` | `label`, `value` or `infinity` | Set a free number. Use `infinity: 1` or `infinity: -1` for an infinite value. |
| `set_slider_bounds` | `label`, `min`, `max` | Edit the endpoints of a free number's slider. |
| `add` | `line` | Run an assignment to a new label after the initial script. |
| `undo` | none | Undo the immediately preceding addition using GeoGebra's construction snapshot. |
| `redefine` | `line` | Assign a new definition to an existing label. |
| `delete` | `label` | Remove the object and its dependents from the construction. Subsequent snapshots omit the deleted labels. |
| `reject` | `line`, optional `error` | Check that the command reports an error and creates no output. With `error`, the kernel's error must be exactly that text (GeoGebra's message is not recorded). |
| `reload_ggb` | none | Save the construction in GeoGebra's file format and open it again. |
| `slider_animation` | `label`, `options` | Check the saved animation step and speed of a slider. The harness supplies the values in `options` from the XML. |
| `outlying_intersections` | `label`, `allowed` | Set whether intersections with the segment, ray, arc or sector `label` may lie outside it (`LimitedPath.setAllowOutlyingIntersections`, as the properties dialog does), and update what depends on it. The snapshot does not show the flag itself: the intersections do. |
| `animate` | `frames` | Run that many frames of the playing sliders at 30 frames per second, the rate of a first frame: every playing number takes one animation step, the newest first, then what depends on the changed ones is updated once. |
| `set_script` | `label`, `event`, `text` | Attach a GGB script to the object for `click`, `update`, `dragEnd` or `change`. |
| `symbolic_input` | `label`, `on` | Whether the input box edits formulas (`GeoInputBox.setSymbolicMode`); a box made by a command does. |
| `click` | `label`, `reported`, `message` | Run the click script of the object. `reported` tells whether an error was reported, `message` is the first one of the reference. |
| `drag_end` | `label`, `reported`, `message` | Run the drag-end script of the object, as at the end of its drag. |
| `run` | `line`, `reported`, `message` | Run one line as a script runs it. The replay compares `message` only when an exception ended an update: `Redefinition failed` for an assignment, `Please check your input` for a command. |
| `look` | optional `label`, `fields`, `seen` | Compare the named presentation fields of the object, or of the first view without a label. |

A `move` step may include `reference_parse_error`, which records whether the
reference threw a parse error during the update. The snapshot still records
the values left in the construction after the edit.

A `move` or `set_number` step may include `reference_fault`, the class name of
the runtime exception that ended the update of the dependents
(`ArrayIndexOutOfBoundsException` or `NegativeArraySizeException`), or null
when the update returned. The object has its new value by then, and the
snapshot records what the exception left behind. The update of a step without
the field returned. The replay compares the exception in both cases.

## Snapshot

A JSON object that maps the labels in the construction after this step to Objects.

A line whose command creates several objects is recorded under the labels
GeoGebra gives them: `p_{1}`, `p_{2}`, … when two or more are defined at
creation, the plain label `p` when only one is. Here `p` is the script label
up to its first `_`, and each output takes the next free index `n`; for
`n < 10` the short form `p_n` must be free too, so an existing `b_1` makes
the outputs `b_{2}` and `b_{3}`. Snapshots can gain indexed boundary
intersection points and indexed vertices of inequalities as their output counts grow.
`Point(list)` and `Intersect(f, h, a, b)` can add points with default labels.
Existing keys are retained. Polygon commands also give labels to their extra outputs:

A line `p = Polygon(...)` also creates the sides of the polygon and, for
`Polygon(A, B, n)`, its new vertices. They are recorded under the labels
GeoGebra gives them (for example `c`, `a`, `b` for `Polygon(A, B, C)`, or
`C`, `D`, `f`, `g`, `h`, `i` for `Polygon(A, B, 4)`). A key that is not a
script label is also allowed when it is one of the labels a `Polygon(...)`
line of the script can give, with the right type:

- `Polygon(A, B, n)`, where `A` and `B` are recorded as points and `n` is
  a number literal or recorded as a number: points labelled from `A`, ...,
  `W`, `Z`, and segments labelled from `f`, `g`, `h`, `i`, `j`, `k`, `l`,
  `m`, `n`, `p`, `q`, `r`, `s`, `t`, `a`, `b`, `c`, `d`, `e`;
- any other `Polygon(...)` with two or more arguments: segments labelled
  after a vertex, the vertex label in lower case; for a one-character
  vertex label also indexed, and for a longer one also the segment labels
  above.

"Labelled from" a letter means the letter itself, or the letter followed
by `_<n>` or `_{<n>}` with `n` a positive integer without leading zeros.
The comparison then checks that `geo-kernel` gave the object the same
label.

Every Object has `type` and `defined`. When `defined` is `false` the object
carries no numeric fields. When it is `true` it carries exactly these:

| `type` | Fields | Meaning |
| --- | --- | --- |
| `point` | `x`, `y` | Cartesian coordinates. |
| `line` | `a`, `b`, `c` | Raw GeoGebra coefficients of `a*x + b*y + c = 0`, not normalised. From schema 5 a coefficient that is `Infinity` or `-Infinity` is written `{ "infinity": 1 }` or `-1`. |
| `segment` | `x1`, `y1`, `x2`, `y2` | Start point and end point, in that order. |
| `circle` | `cx`, `cy`, `r` | Centre and radius. |
| `number` | `value` or `infinity` | The numeric value. From schema 3 a number that is `Infinity` or `-Infinity` in GeoGebra is defined and carries `infinity`, 1 or -1, in place of `value`. |
| `angle` | `value` | The angle in radians, recorded in schema 2. |
| `vector` | `x`, `y` | The vector's coordinates. Where GeoGebra draws it from (its start point) is not recorded. |
| `ray` | `x`, `y`, `a`, `b`, `c` | Start point `(x, y)` and the raw GeoGebra coefficients of the line `a*x + b*y + c = 0` it lies on, not normalised. The ray points along `(b, -a)`. |
| `button` | none | A button (its caption and style are compared by `look`). |
| `boolean` | `value` | `true` or `false`, a JSON boolean. `defined` is `false` only for the prover-only "unknown" state. |
| `function` | `samples` | The values at arguments -8, -4, -2, -1, -0.5, 0, 0.5, 1, 2, 4, 8, as pairs `[argument, value]` in this order. A value that is not finite is a signed sample (below) and boolean values are 1 or 0. For a two-variable slope function, the argument supplies `x` and `y` is zero. An undefined function carries no `samples`. |
| `function_nvar` | `samples_xy` | For an equation side, triples `[x, y, value]` at the function sample coordinates with `y = 1 - 2*x`. A value that is not finite is a signed sample. |
| `image` | | Raster placement is sampled with named corner points. The snapshot of the image records its kind and defined state. |
| `input_box` | `text` | The displayed text of an input box, including an empty string for an unlinked empty box. The link and widget properties are recorded in saved construction fixtures. |
| `text` | `text` | The exact text string, compared without numeric tolerance or whitespace normalization. LaTeX is recorded as the stored markup. Text position, visibility and style are read from saved construction fixtures. |
| `relation` | `reports` | The sorted check name and outcome strings from the numerical relation API. Each string has the form `check=outcome`, with `null` for a missing check or outcome. Conic pairs can add `/touch`, `/intersect`, or `/disjoint` to distinguish reports with the same outcome. Localized dialog text is omitted. |
| `polygon` | `vertices`, `area`, `signed_area` | `vertices` is the list of vertices in order, each `[x, y]`. `area` is GeoGebra's area (never negative), `signed_area` the area with its sign: positive when the vertices run counter-clockwise. |
| `polyline` | `vertices`, `length` | `vertices` is the list of vertices in order, each `[x, y]`, or `null` for an undefined point (GeoGebra leaves a hole there). `length` is the value GeoGebra stores, usually the sum of the lengths of the pieces between two defined points. |
| `piechart` | `center`, `radius`, `fractions` | A world center `[x, y]` and the sector fractions in order, starting at twelve o'clock. A fraction that is not finite is a signed sample. |
| `list` | `elements` | The elements in order, each an Object of its own (`number`, `angle`, `point`, `vector`, `boolean`, `function`, `text` or `list`, defined or not): `{ "type": "list", "defined": true, "elements": [{ "type": "number", "defined": true, "value": 1.0 }, { "type": "list", "defined": true, "elements": [] }] }`. An element that is a point or vector carries `x` and `y` like an object; one that is a polygon, a polyline or a Cartesian curve is recorded like the object, by its vertices, its length or its parameter bounds. So is one that is a line, a segment, a ray, a circle, a conic, an arc or a sector, with the fields of the object. The class of a conic decides its type: a circle that a shear or a stretch made an ellipse of is a `conic`, and a `circle` again at a ratio of one, and a conic without a finite half-axis is a `circle`. |
| `conic` | `conic_type`, `matrix`, and the parts of the type (below) | A general conic: an object made by `Conic`, `Ellipse`, `Hyperbola` or `Parabola`, or the image of one under a transformation. Every other conic object of GeoGebra is a `circle`, an `arc` or a `sector`. |
| `curve` | `start`, `end` | The lower and upper parameters of a Cartesian curve. Length cases measure the coordinates over this interval or a supplied interval. |
| `locus` | `points` | The points of a locus or slope field, in order, each `[x, y, lineTo]`: `lineTo` is `true` when the point is joined to the one before it and `false` when it starts a new piece. `x` and `y` are both `null` for an undefined point, which GeoGebra may append at the end. The harness writes each coordinate on its own: a single `null` coordinate is not finite (before schema 4) or NaN (from schema 4), and from schema 4 an infinite coordinate is a signed sample. See below for the view the points depend on. |
| `stroke` | `points` | The points of a pen stroke, in order, each `[x, y, code]`: the segment code is `1` for the start of a subpath, `0` for a line from the point before, `4` for a control point and `3` for the end of a cubic piece whose two control points come just before. A subpath break is `[null, null, 0]`; `y` alone is `null` where it is not finite. |
| `arc`, `sector` | `value`, `conic_type`, and further fields of the type (below) | A part of a circle or conic (GeoGebra's `GeoConicPart`), made by `CircularArc`, `CircumcircularArc`, `Semicircle` or `Arc` (an `arc`), or by `CircularSector`, `CircumcircularSector` or `Sector` (a `sector`). `value` is the length of an arc and the area of a sector. |

A `conic` carries `conic_type`, a string, and `matrix`, the six numbers
`[A00, A11, A22, A01, A02, A12]` of
`A00*x² + A11*y² + A22 + 2*A01*x*y + 2*A02*x + 2*A12*y = 0` raw as GeoGebra
holds them (`GeoConicND.getMatrix`): not normalised, and scaled by a power of
two when GeoGebra rescales huge or tiny coefficients. The other fields depend
on `conic_type`:

| `conic_type` | Further fields |
| --- | --- |
| `circle`, `ellipse`, `hyperbola` | `midpoint` `[x, y]`, `half_axes` `[a, b]` (first and second axis), `eigenvectors` `[[x, y], [x, y]]` (the directions of the first and second axis) |
| `parabola` | `vertex` `[x, y]`, `p` (the parameter), `eigenvectors` (the first points from the directrix to the focus) |
| `single_point` | `point` `[x, y]` |
| `intersecting_lines`, `parallel_lines`, `double_line` | `lines` `[[x, y, z], [x, y, z]]`, the two lines raw in GeoGebra's order |
| `empty` | none |

An `arc` or `sector` carries `value` and `conic_type`, the type of the conic
it lies on, named as for a `conic`. The further fields depend on that type:

| `conic_type` | Further fields |
| --- | --- |
| `circle`, `ellipse` | `orientation` (`"positive"` or `"negative"`), `start` and `end` (the parameters where the part starts and ends, each in `[0, 2 pi]`, as GeoGebra keeps them: swapped for a negative orientation), `arc_length`, `area` (GeoGebra's `getArcLength` and `getArea`: for an arc of a circle the area between the arc and its chord), `midpoint`, `half_axes` and `eigenvectors` of the conic as for a `conic` |
| `parallel_lines` | `orientation`: a circumcircular part of three collinear points, which is the segment between the first and the last point (positive) or the two rays from them away from each other (negative) |
| `single_point` | none: a circumcircular part of three equal points, with `value` 0 |

GeoGebra keeps the start and end parameters, the arc length, the area and,
for a single point, the orientation of a part of any other type from an
earlier update, so they depend on the history of the construction and are
not recorded.

GeoGebra samples a locus in steps it measures in pixels of the graphics
view: a step is refined while the next point is more than 5 pixels away, a
point is joined to the one before it only when it is close, and the area a
bit larger than the view decides which steps far outside it are refined. So
the points depend on the window of the view. The harness records them in the
window of the headless application, which it checks whenever it records a
locus: x from -4.3 to 11.700000000000001, y from -5.7 to 6.3, 50 pixels per
unit on both axes, only the first graphics view shown. The desktop app supplies
its current sampling window. A locus is recomputed
when its path or a free object its point depends on changes, but not when
the point on the path moves (GeoGebra leaves that point out of the inputs it
updates from). A slider is a script line `a = Slider(min, max)` or
`a = Slider(min, max, increment)` with constant number expressions: a free
number that starts at 0 clamped to `[min, max]`. A one-value interval fixes
the number at that value. Reversed bounds give an initially undefined
number and cannot drive a locus.
GeoGebra also stops sampling a locus when one update of the construction
takes longer than 500 ms, which makes the points depend on the machine; no
case comes near it, and `geo-kernel` has no such limit.

All numbers are finite JSON numbers that round-trip to the same `f64`.
A value that is not finite in GeoGebra is recorded as `defined: false`,
except, from schema 3 on, a number that holds an infinity (see below).
This includes a point at infinity and a circle whose centre is at infinity,
both of which GeoGebra itself reports as defined. A polygon with a vertex at
infinity is recorded as undefined; in a polyline such a vertex is `null`, and
its length is not finite, so the polyline is undefined.

A defined Cartesian curve can also carry `samples_curve`, an array of
`[parameter, [x, y]]` entries at fixed fractions of its parameter interval.
Before schema 4 the coordinate pair is `null` when either coordinate is not
finite. From schema 4 the pair is always written, a `null` pair is refused,
and each coordinate that is not finite is a signed sample. If the array is
present, replay checks every sample at the existing tolerance. A curve inside
a list carries no `samples_curve`: list replay compares its bounds only, so
the loader refuses one.

### Signed samples

A sampled value, a pie fraction or a curve or locus coordinate that is not
finite is written as follows:

| Schema | NaN | `Infinity` | `-Infinity` |
| --- | --- | --- | --- |
| 1 to 3 | `null` | `null` | `null` |
| 4 | `null` | `{ "infinity": 1 }` | `{ "infinity": -1 }` |

So `null` means NaN only in schema 4, and any value that is not finite in
older files. The infinity is written like the sign of an infinite number
(`infinity: 1` or `-1`), as a one-field object in place of the value, for
example `[0.0, { "infinity": 1 }]`. A file before schema 4 must not contain
such an object.

## Comparison rules

These rules are applied by the Rust side (`crates/geo-golden`).

- Two numbers `p` and `q` agree when `|p - q| <= 1e-9 * max(1, |p|, |q|)`.
  An infinite number agrees only with the same infinity.
- An object that is undefined in GeoGebra must be undefined in `geo-kernel`,
  and the other way round.
- The object types must be equal.
- Lines: both sides are normalised so that `(a, b)` has length 1, then the
  triples must agree up to a common sign. Whether the sign agrees is counted
  and reported separately; it does not fail the comparison.
- Lines and rays, scale: whether the kernel holds GeoGebra's raw
  coefficients exactly (every component within `1e-9` times the largest
  component magnitude of the two triples, same sign) is also counted for the
  `ggb-harness` cases and reported per group and defining command; it does
  not fail the comparison.
- Functions and curves compare each sample by the numeric rule, so a
  signed infinity agrees only with the same infinity. A `null` sample
  requires an absent sample or NaN, in every schema. Before schema 4 a
  `null` curve pair requires an absent sample, or NaN in one coordinate with
  the other finite or NaN. From schema 4 each curve coordinate is compared
  on its own, `null` with NaN; a sample the kernel cannot evaluate agrees
  only with `null` in both coordinates. Pie fractions follow the sample
  rule.
- Segments are compared with their end points in order.
- Vectors are compared by `x` and `y`.
- Booleans are compared exactly.
- Rays: the start points must agree, and the coefficients are normalised like
  those of a line, but the sign must agree too: a ray with the opposite sign
  points the other way and fails the comparison. Rays are not counted in the
  line signs.
- Polygons: `area`, `signed_area` and the vertices
  (`Construction::vertices`) must agree, in the same order and number.
- Polylines: `length` and the vertices must agree, in the same order and
  number, with `null` on both sides at the same places.
- Arcs and sectors: `value` must agree with the kernel's value, the
  conic type and the orientation must be equal, and the further numbers of a
  part of a circle or an ellipse must agree with the kernel's record
  (`Construction::arc`), raw.
- Loci: the number of points must be equal, and each point must agree with
  the kernel's (`Construction::locus`) like two numbers per coordinate, with
  the same `lineTo`. A `null` point requires NaN in both coordinates, and a
  single `null` coordinate requires NaN in that coordinate.
- Lists: the number of elements must be equal, and each element is
  compared like an object of its type, nested lists recursively
  (`Construction::elements`).
- Conics: `conic_type` must be equal, and every number of `matrix` and of
  the parts must agree, raw: the matrix with GeoGebra's scale, the
  eigenvectors with their signs and the two lines in GeoGebra's order.
  Whether the matrices also agree up to a common factor is counted and
  reported separately; it does not decide the comparison.

Free vectors come from a script line `v = (x, y)` whose label starts with a
lower-case letter; with an upper-case label the same line makes a point, as in
GeoGebra.

The type `boolean` (the predicate commands) was added the same way.

The types `vector` and `ray`, the moving of a free vector and these rules were
added after the first golden files were written. The addition is backwards
compatible: no existing file changes and the schema version stays 1.
The same holds for the types `polygon` and `polyline`, the lists in their
fields and the labels of the objects `Polygon` creates, added later still.

Script lines may also be arithmetic expressions (group `expr`), such as
`c = a + 2*b`, `d = Distance(A, B) / 2` or `M = (A + B) / 2`. An expression
whose result is a coordinate pair is a vector when its label starts with a
lower-case letter and a point otherwise, whatever its operands are, as in
GeoGebra. An expression that reads no object (`c = 2 + 3`) is evaluated once
and becomes a free number, point or vector, which steps may set or move.
A line `f(x) = ...` defines a function of `x`, recorded under the label `f`;
other lines may apply it (`v = f(2)`, `g(x) = f(x) + 1`).
Expressions and the type `function` were added after the first golden files
were written; no existing file changed and the schema version stays 1.
The type `conic` was added the same way, later still: no existing file
changed and the schema version stays 1. So were the types `arc` and
`sector` and the `move` of a point on a path, later again.

Expressions may also compare and combine booleans and pick a branch with
`If` (group `logic`), and build lists (group `lists`): literals such as
`l = {1, 2, 3}` or `{A, B}`, element access `l(n)` and `Element(l, n)`,
list commands such as `Length`, `Sum`, `Sort`, `Join` and `Sequence`, and
element-wise arithmetic. A constant boolean
or list is an object like any other but cannot be set. The type `list` was
added in schema 1.

The type `locus` and the `Slider` line were added the same way, in schema
2: no existing file changed and the schema version stays 2.

Schema 2 distinguishes `angle` from `number`, including inside lists. Only
schema 1 permits an expected number to match an angle in the kernel.

Schema 3 records a number whose value is `Infinity` or `-Infinity` (group
`infinity`). GeoGebra keeps such a number defined: `GeoNumeric.isDefined`
only refuses NaN. It is written `{ "type": "number", "defined": true,
"infinity": 1 }`, or `-1` for the negative one, also as a list element.
Angles, coordinates and every other value keep the rule above. Schema 1
and 2 wrote an infinite number as `defined: false`. An undefined number
in those files agrees with an undefined value. For the exact case pairs in
`tools/ggb-harness/cases/legacy-infinity.txt`, the loader also restores an
infinity at each matching snapshot position where the new recording
supplies its sign. The original files keep their schema version and bytes.

Schema 4 records the sign of an infinite sample (see "Signed samples"). The
golden files that had a `null` sample were recorded again in schema 4 where
the new recording changed nothing but those samples, the schema field and
the encodings the schema bump implies (an infinite number of a schema 1 or 2
file). A file whose new recording also changed other values, such as the last
bits of a finite sample, keeps its schema and bytes. Its cases with a `null`
sample are paired in `legacy-infinity.txt` with a schema 4 recording of the
same input in the `infinity` group. The two inputs must agree bit for bit,
so a step that sets +0 is not paired with one that sets -0. The loader checks
every object of every step of such a pair: the same labels, types and
definedness, the same list lengths, sample positions, curve bounds, identical
curve parameters and locus `lineTo` flags, and finite values within the
comparison tolerance (the rounding of another platform), zeros with the same
sign. One agreeing object cannot cover a contradictory one. At each `null`
sample, pie fraction, curve pair or locus coordinate the loader takes the
recorded sign of an infinity, keeps `null` where the recording has NaN, and
refuses the pair where one side is finite and the other is not. A locus is
checked coordinate by coordinate. A legacy
case whose own file is in schema 4 needs no pair, and the loader refuses a
pair whose original is recorded in schema 4. The pairs left are the five
cases of `intersections/selectorreview.json`, which has no case input to
record it again from, and `calculus-degree-008`, whose file in schema 4
would change the outcome of `calculus-degree-010`.

Schema 5 records a line with an infinite coefficient, such as `y = c x` with
`c = 1 / 0`: `GeoLine.isDefined` only refuses NaN and a zero normal, so
GeoGebra keeps the line defined. Each infinite coefficient is written like
an infinite sample, `{ "infinity": 1 }` or `-1`; a line with a NaN
coefficient stays undefined. Before schema 5 such a line was written as
`defined: false`. Two lines of which one has an infinite coefficient agree
when the same coefficients are infinite, their signs agree up to one common
sign, and the finite coefficients, each line scaled by its largest finite
magnitude, agree with that sign. The `infinity` group was recorded again in
schema 5. Its `outputs.json` keeps schema 4 and its bytes, because the new
recording also changed the last bit of a finite sample.

Script lines may also be equations in `x` and `y` (group `equations`),
written `label: lhs = rhs` as GeoGebra's input bar reads them: a linear
equation makes a `line` (the raw coefficients of its normal form `lhs -
rhs`), a quadratic one a `conic` (recorded like every general conic), and
`y = <rhs in x>` of any other kind a `function`. An equation whose
coefficients read objects is a dependent object; the steps change the
numbers it reads and move the points it reads. Equations and these forms
were added the same way: no existing file changed and the schema version
stays 1.

## Known gaps

The `cas` group is recorded with the native Giac oracle. Its construction
snapshots compare symbolic function results by their sampled values. Finite solution lists are
recorded in ascending numeric order and system solutions in lexicographic
tuple order. Sorting retains duplicate entries and preserves the coordinate
order inside each solution tuple. Assignment lines are compared by their
coefficients up to scale. CAS rows compare printed forms as described above.

A case that `geo-kernel` cannot reproduce yet is listed in
`crates/geo-golden/known-gaps.toml` with a reason and the exact objects that
disagree, as `step:label`. The test fails when a listed case disagrees
anywhere else or starts to agree, so an entry can neither hide a new
difference nor go stale.

## Stored construction files (`golden/ggb/`)

For every case of the groups written by `ggb-harness`, `golden/ggb/<group>/<case id>.xml`
holds the construction file GeoGebra itself writes after the script has run, that is,
the text `app.getXML()` returns, which is the content of `geogebra.xml` in a saved
`.ggb` file. It is the state of `snapshots[0]` of the same case, with the
final CAS table appended for `casview` cases, or the final grid for
`spreadsheet` cases, so the importer
(`crates/geo-import`) can be checked against the golden values. About every 50th case
also has a `<case id>.ggb`, the zip archive of GeoGebra's own writer without a thumbnail
(`geogebra.xml`, `geogebra_defaults2d.xml`, `geogebra_javascript.js`), for the zip path.
Nothing in these files is edited after GeoGebra has written it;
`tools/ggb-harness/harness.sh ggb` rewrites them. The XML is byte-identical between runs;
the `.ggb` files differ only in the modification times of their zip entries.

The header carries no path, user name or host name: `<geogebra format="5.0"
version=... app="classic" platform="a" ...>` without an `id`, and
`<construction title="" author="" date="">` with empty fields.

What the importer reads, and where GeoGebra writes it (`MyXMLHandler`,
`GeoElement.getXML`, `AlgoElement.getXML`):

- A free point, vector or number is written as `<expression label= exp=>` followed by
  its `<element>`. The `exp` text is rounded to the decimals of the file; the exact value
  is in the element: `<coords x= y= z=>` (homogeneous, `z = 0` for a vector and for a
  point at infinity) or `<value val=>`. A point and a vector differ by the element
  `type`, not by the label.
- A dependent object is `<command name=><input a0= a1=/><output a0= a1=/></command>`
  followed by one `<element>` per labelled output. An output without a label (an
  object that was undefined when it was created) has an empty name and no element.
- The images of the end points of a transformed segment are separate commands
  followed by `Segment`, not one `Mirror` of the segment.
- `AlgoDistanceLineLine.setInputOutput` writes `input[0] = h; input[1] = g`, the
  reverse of the order it computes in. `GeoLine.distance(GeoLine)` is 0 for lines
  that are not parallel and treats two lines as parallel when
  `isZero(g.x * y - g.y * x)` on the raw coefficients. The order can matter for
  small coefficients, for example when a line is defined by points about 1e-6
  apart. The distance of a point of the second line is measured using the
  normalization of the first. Reading the file back evaluates the saved order, so
  GeoGebra computes another value than before saving for these lines.
  `tools/ggb-harness/saved/make_distance_reload.py` records the Java reader's
  five values in `golden/ggb/distance-reload.snapshot`. The import oracle uses
  these values. The kernel golden tests still compare the values before saving.
- `Intersect` of a line and a conic, or of two conics, is saved without an index
  and lists both points as outputs (`a0`, `a1`); the importer maps output `n` to
  `Intersect(a, b, n + 1)`. `Polygon` lists the polygon, its sides and (for
  `Polygon(A, B, n)`) the new vertices, in an order other than the one the
  kernel creates them in; the importer matches them by label.
- The same files after the free points were moved are in `golden/ggb/saved/`:
  `<id>.xml` and `<id>.snapshot` (the golden field format of every labelled
  object, taken in the same state; extension `.snapshot` so the golden loader
  skips it). They come from `tools/ggb-harness/saved/saved.json`
  (`harness.sh saved`).
- Several `<construction>` sections: GeoGebra's `MyXMLHandler` appends the
  elements of each, and so does the importer (with a note).
- An angle command's inputs are objects; numbers in command inputs are written
  as text (`30°`) or plain radians whatever the `<angleUnit>`, which only
  affects display, so the unit does not change what the importer computes
  (`saved/` has cases under both units).
- `<fixed>`, `<auxiliary>`, `<condition>` and a vector's `<startPoint>` are
  counted and reported as notes; no value depends on them.
- `<kernel>`: `<continuous val=>`, `<decimals val=>`, `<angleUnit val=>`.
- `<show object=>` of an element: `false` for an object that is hidden.


An `implicit` object records the polynomial coefficient matrix in ascending
powers of x (rows) and y (columns), its equation text, and whether the input
form is selected. A defined equation without a polynomial matrix records
`residual` instead of `coefficients`. Its five values are the implicit
function at (−1, 0), (0, 0), (1, 1), (2.25, −1) and (4, 2), using the
signed sample encoding. Equation text and input form are checked in both
representations.
For `LocusEquation` and `Envelope` the replay accepts the equation with every
sign changed: it is the same curve, and the reference's sign depends on
hash-set order.

## Spreadsheet actions

A case in group `spreadsheet` contains one initial construction snapshot
and a nonempty `spreadsheet` array. An `edit` gives the address in `cell`
and the typed text in `input`. A leading equals sign enters a formula.
An empty input clears the cell. A `command` gives the algebra or scripting
input and an `observe` array of construction labels to track. A `drag`
gives the source in `cell` and the destination in `target`. The `undo`
and `redo` actions need no inputs. A `reload` saves and reopens the
construction. A `degree_mode` selects degrees before entering cells.
A `visibility` action hides the named cell and a `show` action shows it. Each
subsequent step records the visibility of those cells under `visible`.
A `load` opens the XML in `input` and records `view.show_grid` and
`view.first_column_width` from its spreadsheet settings.

An `analyze_one_variable` action gives the selection anchor in `cell` and
the other endpoint in `target`. Both may be the same address. It records
the raw statistics model for a finite numeric row or column, including
after subsequent actions until another launch or document replacement.
The optional `analysis` record contains `group_type: "RAWDATA"`, raw
numeric `values` in sheet order, and the ordered `rows`. Each row carries
its reference statistic `id`, `command`, and raw `value`. A non-finite
result has a null value and a `non_finite` string (`NaN`, `Infinity`, or
`-Infinity`). The harness drives the shared source and statistics models
headlessly and checks construction membership after their temporary
objects are removed. This action models the confirmed source in Classic.

The toolbar modes and the block edits take the selection from `cell` to
`target`. A `create` gives the `mode` (`list`, `list_of_points`, `matrix`,
`table_text` or `polyline`) and the dialog's choices `by_value`,
`by_column`, `right_to_left` and `transpose`. An `auto` gives the function
`mode` (`sum`, `mean`, `count`, `min` or `max`) and `shift`; an
`auto_target` fills the cell `at` from the selection. A `fix` fixes the
cell. These steps also record `labels`, the objects that are not cells in
construction order, `definitions` of the dependent objects, `shown`, the
visibility of the labelled objects, and from then on `outputs` of all of
them. The modes run on the shared processors of the reference. A
`show_object` and a `show_label` run these entries of the menu of the sheet
(`SpreadsheetContextMenu`) on the selection.

An `observe_flags` does nothing but record `flags` from there on: for every
labelled object the words `show` (its show flag, `isSetEuclidianVisible`),
`drawn` (`isEuclidianVisible`), `label` (`isLabelVisible`), `auxiliary` and
`locked` that are true of it. The recordings show the labels of new points,
numbers, angles and truth values only, as `LabelSettings` starts. An
`observe_order` records `order`, the cells in construction order. The cases of
`spreadsheet_drawing.json` keep the undo points of the desktop program, which
stores one also when nothing changed.

A `fill` drags the fill handle of the selection over the cells from `at` to
`at_end`. `copy`, `cut` and `delete` act on the selection; a copy or a cut
records the text of the `clipboard`. A `paste` writes the copied cells, or
the text in `input`, at the selection. `insert_left`, `insert_right`,
`insert_above`, `insert_below`, `delete_columns` and `delete_rows` move the
cells beside the selection. An `import` without a cell replaces the sheet
with the table in `input`; `csv` picks the reader of a comma separated file.

A `trace` starts to trace `object`, at `start_column` and `start_row`
(numbered from zero) when they are given. A `trace_option` sets the option
`mode` (`column_reset`, `row_limit`, `show_label`, `trace_list`, `copy`,
`start_row` or `rows`) to `value`. `trace_erase`, `trace_remove` and
`trace_pause` (with `value`) act on the traces. A `trace_move` drags
`object` through `samples` in one drag; a `trace_animate` moves a number
through them as animation frames. The first of these steps and those after
it record `traces`, the attributes of the `<spreadsheetTrace>` element of
each traced object without the defaults.

Each action records `cells`, the occupied canonical addresses mapped to
the strings drawn by the reference spreadsheet. An absent cell is absent
from this map. The strings are compared exactly, including rounding and
undefined values. `outputs` maps all labels observed so far to the usual
typed object records. Those records use the ordinary snapshot comparison
rules and number tolerance.


The reference file writes spreadsheet objects as labelled construction
expressions and elements. The `<spreadsheetView>` stores the view
settings. The exporter preserves grid editor inputs in a
`geokernel_spreadsheet.xml` archive entry with
`<spreadsheetView><cell label="A1" input="1.250"/></spreadsheetView>`.
In the archive entry, this text is editor metadata for cells restored from
the main construction. The importer also accepts a cell element inside
the main file's spreadsheet view or construction.
