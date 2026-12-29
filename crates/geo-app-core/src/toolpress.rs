// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HitDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/modes/ModeDeleteLocus.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/TextDispatcher.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDispatcher.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! How a construction tool takes the pointer: it picks when the button goes
//! down, a drag-creating tool takes its second point at the release, and
//! the new points go on the objects under the pointer. No UI types: the
//! window hands in positions in the drawing area and the view transform it
//! painted.
//!
//! - The press picks at once (`switchModeForMousePressedND`; spec E1). A
//!   new point is resolved by `new_point_at` (spec E2).
//! - The line, segment, ray, vector, circle and regular polygon tools also
//!   make their object by press, drag and release
//!   (`isModeCreatingObjectsByDrag`; spec E3): with the first point picked,
//!   a press waits for its release, and a release that ends a drag away
//!   from the press (beyond the point selection distance) picks there.
//! - The point tool's press makes or finds a point that a drag then moves
//!   (`wrapMouseDraggedND`; spec E4).
//! - The delete tool's drag beyond the click threshold is an eraser: every
//!   object that a square around the pointer meets is deleted, the
//!   whole stroke one undo step (`ModeDeleteLocus.handleMouseDraggedForDelete`,
//!   `storeUndoAfterDrag`; spec E11). A pen stroke loses only the part under
//!   the square, a drag that meets a pen stroke first takes pen strokes only,
//!   and a picture stays (see `App::erase_at`).
//! - The fit line tool drags a selection rectangle out of a press on
//!   empty space (`allowSelectionRectangle`), and takes what it encloses at
//!   the release (`processSelectionRectangle`); a press on an object picks
//!   and drags nothing.

use crate::app::App;
use crate::hit::{self, Reach};
use crate::interact::{self, ViewTransform};
use crate::rectangle::{self, Selection};
use crate::tools::{
    creates_by_drag, cut_arg_rank, cut_of, cuts_single, new_points_on_objects, NewPoint, Outcome,
    Pick, Tool, MAX_RIGID_VERTICES,
};
use crate::workbench::{RubMode, Rubbed};
use geo_kernel::kernel::{Id, Kind, Value};

#[path = "toolpress/axes.rs"]
mod axes;
#[path = "toolpress/hits.rs"]
mod hits;
#[path = "toolpress/kinds.rs"]
mod kinds;
#[path = "toolpress/new_points.rs"]
mod new_points;
use axes::is_conic;
pub use axes::AxisToMove;
use hits::{Hit, PressHits};
use new_points::is_a_path;

/// Polygon preparation and vertex reads allowed for one constraint pick.
const CONSTRAINT_VERTEX_WORK: usize = hit::SHAPE_HIT_WORK;

/// Vertices read for the objects that a fit line rectangle may enclose
/// besides points and lists.
const MAX_RECTANGLE_VERTICES: usize = 4096;
/// The points the fit line tool takes from one selection
/// (`fitLine`: `addSelectedPoint(hits, 999, ..)`).
const MAX_FIT_LINE_POINTS: usize = 999;

/// Label probes allowed for the outputs of one Roots or Extremum click.
const ANALYSIS_LABEL_WORK: usize = 4096;

/// Candidate labels allowed for each of the two polygon Area outputs.
const AREA_LABEL_CANDIDATES: usize = 2048;

/// The labels of the text and the anchor point of a polygon's area,
/// `Text` and `Point` with the polygon's label (`TextDispatcher`), and the
/// objects that hold them already. `GeoElement.setLabel` gives such an
/// object the first free index label (`getIndexLabel`: `Pointp_{1}`) and
/// the new object the label.
type AreaLabels = (String, String, Vec<(String, String)>);

fn polygon_area_labels(polygon: &str, taken: impl Fn(&str) -> bool) -> Option<AreaLabels> {
    if polygon.len() > crate::tools::MAX_PLACED_TEXT_CHARS {
        return None;
    }
    let stem = polygon.replace(['_', '{', '}'], "");
    let mut renames: Vec<(String, String)> = Vec::new();
    let mut claim = |base: String| {
        if taken(&base) {
            let moved = (1..AREA_LABEL_CANDIDATES)
                .map(|i| format!("{base}_{{{i}}}"))
                .find(|label| !taken(label) && renames.iter().all(|(_, to)| to != label))?;
            renames.push((base.clone(), moved));
        }
        Some(base)
    };
    let point = claim(format!("Point{stem}"))?;
    let text = claim(format!("Text{stem}"))?;
    Some((text, point, renames))
}

fn area_vertex_names<'a>(labels: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut subject = String::new();
    for label in labels {
        if subject.len() + label.len() > crate::tools::MAX_PLACED_TEXT_CHARS {
            return None;
        }
        subject.push_str(label);
    }
    Some(subject)
}

/// The area text of a polygon, or its perimeter text with the number
/// `perimeterp` (`createPerimeterText`).
/// The inversion of a ray through two named points inverts the points too
/// (`GeoRay.createTransformedObject` for `AlgoJoinPointsRay`:
/// `Transform.transformPoints` labels `A'` and `B'` before the arc).
fn invert_ray_points(wb: &crate::workbench::Workbench, outcome: &mut Outcome) {
    let Outcome::Run(lines) = outcome else {
        return;
    };
    let c = wb.construction();
    let Some((image, rhs)) = lines.last().and_then(|line| line.split_once(" = ")) else {
        return;
    };
    let Some(("Reflect", args)) = geo_kernel::script::split_call(rhs) else {
        return;
    };
    let [ray, circle] = args.as_slice() else {
        return;
    };
    let (ray, circle) = (ray.trim(), circle.trim());
    if c.id(ray).map(|id| c.kind(id)) != Some(Kind::Ray) {
        return;
    }
    let Some(("Ray", points)) = wb.definition(ray).and_then(geo_kernel::script::split_call) else {
        return;
    };
    let points: Vec<&str> = points.iter().map(|point| point.trim()).collect();
    let is_point = |label: &str| c.id(label).is_some_and(|id| c.kind(id) == Kind::Point);
    if points.len() != 2 || !points.iter().all(|point| is_point(point)) {
        return;
    }
    let image = image.to_owned();
    let mut images: Vec<String> = Vec::new();
    let mut inverted = Vec::new();
    for point in points {
        let label = crate::labels::primed(point, Kind::Point, |l| {
            c.id(l).is_some() || l == image || images.iter().any(|taken| taken == l)
        });
        inverted.push(format!("{label} = Reflect({point}, {circle})"));
        images.push(label);
    }
    let at = lines.len() - 1;
    lines.splice(at..at, inverted);
}

fn polygon_area(
    c: &geo_kernel::Construction,
    polygon: Id,
    (x, y): (f64, f64),
    perimeter: bool,
) -> Outcome {
    use crate::describe::exact;
    use crate::text::tool_caption;
    use geo_kernel::algo::polygon::PolygonDef;
    use geo_kernel::kernel::appearance::Appearance;
    use geo_kernel::script::{saved::Property, text::literal};
    use geo_kernel::Def;

    let mut shape_work = CONSTRAINT_VERTEX_WORK;
    if c.vertices_with_work(polygon, &mut shape_work).is_none() {
        return Outcome::Ignored;
    }
    let label = c.label(polygon);
    let Some((text, point, renames)) = polygon_area_labels(label, |name| c.id(name).is_some())
    else {
        return Outcome::Ignored;
    };
    let vertices = match c.def(polygon) {
        Def::Polygon(PolygonDef::Polygon(vertices)) => c.list(vertices),
        _ => &[],
    };
    // A polygon with an anonymous vertex uses its own label in the caption
    // and leaves all vertex label visibility unchanged.
    let vertices = if vertices.iter().any(|&id| c.label(id).starts_with('\0')) {
        &[]
    } else {
        vertices
    };
    let Some(subject) = area_vertex_names(vertices.iter().map(|&id| c.label(id))) else {
        return Outcome::Ignored;
    };
    let subject = if subject.is_empty() { label } else { &subject };
    // `PerimeterOfA` of the Polish menu
    let word = if perimeter {
        "Obwód"
    } else {
        tool_caption(Tool::Area)
    };
    let caption = literal(&format!("{word} {subject} = "));
    let mut lines = Vec::with_capacity(8 + renames.len());
    for (from, to) in &renames {
        lines.push(format!("Rename({from}, {})", literal(to)));
    }
    let value = if perimeter {
        let stem = label.replace(['_', '{', '}'], "");
        let Some(number) = (0..AREA_LABEL_CANDIDATES)
            .map(|i| match i {
                0 => format!("perimeter{stem}"),
                i => format!("perimeter{stem}_{{{i}}}"),
            })
            .find(|name| c.id(name).is_none() && *name != text && *name != point)
        else {
            return Outcome::Ignored;
        };
        lines.push(format!("{number} = Perimeter({label})"));
        number
    } else {
        format!("Text({label})")
    };
    lines.extend([
        format!("{point} = PointIn({label})"),
        format!("SetCoords({point}, {}, {})", exact(x), exact(y)),
        format!("SetVisibleInView({point}, 1, false)"),
        format!("{text} = Text({caption} + {value}, {point})"),
    ]);
    let anchor_style = Appearance {
        auxiliary: Some(true),
        ..Appearance::default()
    };
    lines.push(
        Property::Appearance {
            label: point,
            style: Box::new(anchor_style),
        }
        .to_string(),
    );
    let text_style = Appearance {
        text_background: Some([255; 4]),
        ..Appearance::default()
    };
    lines.push(
        Property::Appearance {
            label: text,
            style: Box::new(text_style),
        }
        .to_string(),
    );
    for &id in vertices {
        let mut style = c.drawing_style(id);
        if !style.show_label {
            style.show_label = true;
            style.label_edited = true;
            lines.push(
                Property::DrawingStyle {
                    label: c.label(id).to_owned(),
                    style,
                }
                .to_string(),
            );
        }
    }
    Outcome::Run(lines)
}

/// The tool names each output of a multi-output command with a default
/// label (`setLabels(null, ..)`): `{f, g} = Tangent(A, c)`, not `f_1`, `f_2`,
/// and `{A, B} = Intersect(f, c)`.
fn label_each_output(
    c: &geo_kernel::Construction,
    lines: &mut [String],
    kind: Kind,
    is_taken: &dyn Fn(&str) -> bool,
) {
    let Some(last) = lines.last_mut() else {
        return;
    };
    let Some((label, rhs)) = last.split_once(" = ") else {
        return;
    };
    let Some(Ok(count)) = geo_kernel::script::multi_output_count(c, rhs) else {
        return;
    };
    // Nothing is listed before an update defines one of the lines.
    if geo_kernel::script::has_no_defined_line(c, rhs) {
        let others = ", \"\"".repeat(count - 1);
        *last = format!("{{\"{label}\"{others}}} = {rhs}");
        return;
    }
    // Two circles that cross: the tangents that are not defined get their
    // names later. The points that are not on an arc and the tangents that
    // do not touch it get none.
    let arc = geo_kernel::script::split_call(rhs).is_some_and(|(_, args)| {
        let mut kinds = args.iter().filter_map(|arg| Some(c.kind(c.id(arg)?)));
        kinds.any(|kind| matches!(kind, Kind::Arc | Kind::Sector))
    });
    let defined = (kind == Kind::Line || arc)
        .then(|| geo_kernel::script::initial_output_slots(c, rhs))
        .flatten()
        .filter(|slots| arc || slots.iter().filter(|&&defined| defined).count() > 1);
    let mut next = Some(label.to_owned());
    let mut names: Vec<String> = Vec::new();
    for at in 0..count {
        if defined.as_ref().is_some_and(|slots| !slots[at]) {
            names.push(String::new());
            continue;
        }
        let name = next.take().unwrap_or_else(|| {
            crate::labels::next_label(kind, |l| is_taken(l) || names.iter().any(|n| n == l))
        });
        names.push(name);
    }
    // the points of a curve are as many as there are: one of them takes the
    // name alone too
    let on_curve = geo_kernel::script::split_call(rhs).is_some_and(|(_, args)| {
        let mut kinds = args.iter().filter_map(|arg| Some(c.kind(c.id(arg)?)));
        kinds.any(|kind| kind == Kind::Curve)
    });
    if names.len() > 1 || on_curve {
        *last = format!("{{{}}} = {rhs}", names.join(", "));
    }
}

fn rigid_copy_size(c: &geo_kernel::Construction, polygon: Id) -> Option<usize> {
    let mut left = CONSTRAINT_VERTEX_WORK;
    let count = c.vertices_with_work(polygon, &mut left)?.size_hint().0;
    (3..=MAX_RIGID_VERTICES).contains(&count).then_some(count)
}

/// The crossings a click of the intersect tool compares to find the one
/// nearest the pointer.
const MAX_SINGLE_CROSSINGS: usize = 64;

/// The side of the eraser's square, in pixels
/// (`EuclidianConstants.DEFAULT_ERASER_SIZE`).
pub const ERASER_SIZE: u16 = 20;
/// The sides that the style bar of the delete tool offers
/// (`EuclidianSettings.DELETE_SIZES`).
pub const ERASER_SIZES: [u16; 3] = [ERASER_SIZE, 40, 80];

/// What a construction tool's press did, kept until its release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolPress {
    /// Where the press was, in the drawing area.
    pub at: (f64, f64),
    /// The press picks nothing: a drag-creating tool with its first point
    /// waits for the release.
    pub deferred: bool,
    /// The press picked or placed something (a drag after it does not pan).
    pub acted: bool,
    /// The point the press made or found with the point tool, which a drag
    /// moves.
    pub point: Option<Id>,
    /// The press made `point`: its drag belongs to the same step.
    pub made: bool,
    attachment: Option<Id>,
    /// A point that the press made on a path and that the pointer does not
    /// hit there.
    beside: Option<Id>,
    /// The existing point a press of the circle with radius tool found: the
    /// release decides between the radius dialog and a drag radius.
    pub radius_center: Option<Id>,
    /// A transformation tool's press on empty space: a drag pulls a
    /// selection rectangle, a click acts on its release.
    pub empty: bool,
    /// Where the pointer was moved last, and how often it was.
    last: (f64, f64),
    moves: u8,
    /// A move started farther from the press than the drag threshold.
    dragged: bool,
}

impl ToolPress {
    /// The pointer moves to `pos`. A move that starts beyond `threshold` makes
    /// the press a drag: the reference compares the position of the move
    /// before (`wrapMouseDraggedND`: `isDraggingBeyondThreshold`).
    fn observe(&mut self, pos: (f64, f64), threshold: f64) {
        if pos != self.last {
            self.dragged |= self.moves > 0 && self.is_beyond(self.last, threshold);
            self.last = pos;
            self.moves = self.moves.saturating_add(1);
        }
    }

    /// Whether the release at `pos` ends a drag. One jump of the pointer is
    /// all that is left of the moves of a quick one.
    fn is_drag(mut self, pos: (f64, f64), threshold: f64) -> bool {
        self.observe(pos, threshold);
        self.dragged || self.moves == 1 && self.is_beyond(pos, threshold)
    }

    fn is_beyond(&self, pos: (f64, f64), threshold: f64) -> bool {
        (pos.0 - self.at.0).abs().max((pos.1 - self.at.1).abs()) > threshold
    }
}

/// When the tool sees a click.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// At a press, or at the release where the press waits for it: a new
    /// point is made.
    Press,
    /// At the release of a press that hit something: no point is made.
    Release,
    /// At the release of a drag that draws from point to point: the tool
    /// takes the new point wherever it lands.
    Drag,
}

/// The kinds a new point can be put on (`Path` in the reference; polygons
/// are left out, `hits.removePolygons`, their sides are segments). A conic
/// of any type is a path there, hit by its stroked outline
/// (`PATH_NO_FILL_HIT`).
/// The point `chooseGeo` takes of the points `ids`: of those in the top
/// layer, the point on a path or in a region made last, else the free point
/// made last, else the point made first.
fn choose_point(c: &geo_kernel::kernel::Construction, ids: &[Id]) -> Id {
    use geo_kernel::algo::path::PathDef;
    use geo_kernel::Def;
    let top = ids.iter().map(|&id| c.drawing_style(id).layer).max();
    let top: Vec<Id> = ids
        .iter()
        .copied()
        .filter(|&id| Some(c.drawing_style(id).layer) == top)
        .collect();
    let on_path = |id: Id| {
        matches!(
            c.def(id),
            Def::Path(
                PathDef::On { .. }
                    | PathDef::OnParam { .. }
                    | PathDef::InRegion { .. }
                    | PathDef::FixedEndpoint { .. }
                    | PathDef::RigidEndpoint { .. }
                    | PathDef::RigidCopyEndpoint { .. }
            )
        )
    };
    top.iter()
        .copied()
        .filter(|&id| on_path(id))
        .max()
        .or_else(|| top.iter().copied().filter(|&id| c.def(id).is_free()).max())
        .or_else(|| top.iter().copied().min())
        .unwrap_or(ids[0])
}

fn is_path(c: &geo_kernel::kernel::Construction, id: Id) -> bool {
    use geo_kernel::algo::arc::ArcDef;
    use geo_kernel::kernel::Def;
    match c.kind(id) {
        Kind::Line | Kind::Segment | Kind::Ray | Kind::Circle | Kind::Conic | Kind::PolyLine => {
            true
        }
        Kind::Arc | Kind::Sector => match c.def(id) {
            Def::Arc(ArcDef::ConicParameters { conic, .. }) => c.kind(conic) == Kind::Circle,
            _ => true,
        },
        _ => false,
    }
}

impl App {
    /// Whether the object `id` is drawn (and so can be hit); the show/hide
    /// tool draws the hidden objects it shows.
    fn hittable(&self, id: Id) -> bool {
        self.wb.is_drawn(id)
    }

    /// A click of the intersect tool on two objects at once completes it
    /// (`singlePointWanted`: the click selects both): the crossing nearest
    /// the pointer for the pairs with a single point
    /// (`getClosestPointIndex`), every crossing for the others.
    fn intersect_crossing(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        (a, b): (Id, Id),
    ) -> Outcome {
        let c = self.wb.construction();
        let (a, b) = if cut_arg_rank(c.kind(b)) < cut_arg_rank(c.kind(a)) {
            (b, a)
        } else {
            (a, b)
        };
        let single = cuts_single(c.kind(a), c.kind(b));
        let rhs = self.crossing_definition(a, b, single, t, t.screen_to_world(pos.0, pos.1));
        let c = self.wb.construction();
        let is_taken = |label: &str| c.id(label).is_some();
        let label = crate::labels::next_label(Kind::Point, is_taken);
        let mut lines = vec![format!("{label} = {rhs}")];
        label_each_output(c, &mut lines, Kind::Point, &is_taken);
        self.tool.reset();
        Outcome::Run(lines)
    }

    /// The command for the crossings of `a` and `b`, or for a `single` one,
    /// the nearest to `(x, y)`.
    fn crossing_definition(
        &mut self,
        a: Id,
        b: Id,
        single: bool,
        t: &ViewTransform,
        (x, y): (f64, f64),
    ) -> String {
        let c = self.wb.construction();
        let (a, b) = (c.label(a).to_owned(), c.label(b).to_owned());
        let all = format!("Intersect({a}, {b})");
        let mut rhs = all.clone();
        if single {
            let count = geo_kernel::script::multi_output_count(c, &all)
                .and_then(Result::ok)
                .unwrap_or(0)
                .min(MAX_SINGLE_CROSSINGS);
            let mut best: Option<(f64, usize)> = None;
            for n in 1..=count {
                if let Some((px, py)) = self.wb.probe_point(&format!("Intersect({a}, {b}, {n})")) {
                    let d = (px - x).hypot(py - y);
                    if best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, n));
                    }
                }
            }
            if let Some(seeded) = self.crossing_from_pointer(&all, t, (x, y)) {
                rhs = seeded;
            } else if let Some((_, n)) = best {
                rhs = format!("Intersect({a}, {b}, {n})");
            }
        }
        rhs
    }

    /// `rhs`, the intersection of a function that is no polynomial with a
    /// line or a function, looked for from the pointer
    /// (`AlgoIntersectFunctionLineNewton` with the `initPoint` of
    /// `intersect`); `None` where that gives the point of `rhs`, to a pixel.
    fn crossing_from_pointer(
        &mut self,
        rhs: &str,
        t: &ViewTransform,
        (x, y): (f64, f64),
    ) -> Option<String> {
        let ("Intersect", args) = geo_kernel::script::split_call(rhs)? else {
            return None;
        };
        let [a, b] = args.as_slice() else {
            return None;
        };
        let c = self.wb.construction();
        let kinds = [c.kind(c.id(a)?), c.kind(c.id(b)?)];
        let graph = |kind| {
            matches!(
                kind,
                Kind::Function | Kind::Line | Kind::Segment | Kind::Ray
            )
        };
        let single = geo_kernel::script::multi_output_count(c, rhs)
            .is_none_or(|count| count.is_ok_and(|count| count == 1));
        if !kinds.contains(&Kind::Function) || !kinds.into_iter().all(graph) || !single {
            return None;
        }
        let seeded = format!("Intersect({a}, {b}, ({x}, {y}))");
        let from_pointer = self.wb.probe_point(&seeded)?;
        let first = self.wb.probe_point(rhs);
        let pixel = |(x, y): (f64, f64)| t.world_to_screen(x, y);
        let same = first.is_some_and(|first| {
            let ((ax, ay), (bx, by)) = (pixel(first), pixel(from_pointer));
            (ax - bx).hypot(ay - by) < 1.0
        });
        (!same).then_some(seeded)
    }

    /// The path or the region (`true`) that Attach / Detach takes of `hits`.
    fn constraint_at(
        &self,
        hits: &PressHits,
        t: &ViewTransform,
        pos: (f64, f64),
    ) -> Option<(Id, bool)> {
        let c = self.wb.construction();
        let paths = |hit: &Hit| hit.kind == Kind::Polygon || is_a_path(c, hit.id);
        let path = self.choose(&hits.of(paths))?;
        let polygon = matches!(c.kind(path), Kind::Segment | Kind::Polygon)
            .then(|| self.choose(&hits.of(|hit| hit.kind == Kind::Polygon)))
            .flatten();
        let boundary = |id: &Id| hit::polygon_boundary(c, *id, t, pos, &hits.reach);
        let object = polygon.filter(boundary).unwrap_or(path);
        // Alt makes Attach / Detach take the region, not the path
        // (`attachDetach`: "press alt to force region")
        let conic = matches!(c.kind(object), Kind::Circle | Kind::Conic);
        let forced = self.press_alt.then(|| polygon.or(conic.then_some(object)));
        if let Some(region) = forced.flatten() {
            return Some((region, true));
        }
        // a filled conic is a `Region` too: its inside takes the point
        let mut hits = hits.list.iter();
        Some((object, hits.any(|hit| hit.id == object && hit.inside)))
    }

    fn attach_detach_click(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        hits: &PressHits,
    ) -> Outcome {
        use geo_kernel::algo::path::PathDef;
        use geo_kernel::Def;

        let c = self.wb.construction();
        let point = self.choose(&hits.of(|hit| hit.kind == Kind::Point));
        let existing = self.tool.picks().first().cloned();
        if let Some(id) = point {
            let label = c.label(id).to_owned();
            if matches!(
                c.def(id),
                Def::Path(
                    PathDef::On { .. }
                        | PathDef::OnParam { .. }
                        | PathDef::InRegion { .. }
                        | PathDef::FixedEndpoint { .. }
                )
            ) {
                let Value::Point { x, y } = c.value(id) else {
                    return Outcome::Ignored;
                };
                self.tool.reset();
                return Outcome::Run(vec![format!(
                    "{label} = $point({}, {})",
                    x + 20.0 / t.xscale(),
                    y + 20.0 / t.yscale()
                )]);
            }
            if !matches!(c.def(id), Def::FreePoint { .. }) {
                return Outcome::Ignored;
            }
            if let Some(first) = existing.as_ref().filter(|pick| pick.kind() != Kind::Point) {
                return self.attach_to(
                    t,
                    pos,
                    &label,
                    first.label(),
                    self.tool.attachment_region(),
                );
            }
            if existing.is_none_or(|pick| pick.label() == label) {
                return self.tool.set_attachment_pick(
                    Pick::Object {
                        label,
                        kind: Kind::Point,
                    },
                    false,
                );
            }
            return Outcome::Ignored;
        }
        if hits.top().len() < hits.list.len() {
            // a text or a number hides what is under it
            return Outcome::Ignored;
        }
        let Some((id, region)) = self.constraint_at(hits, t, pos) else {
            return Outcome::Ignored;
        };
        let label = c.label(id).to_owned();
        if let Some(first) = existing.as_ref().filter(|pick| pick.kind() == Kind::Point) {
            return self.attach_to(t, pos, first.label(), &label, region);
        }
        if existing.is_none_or(|pick| pick.label() == label) {
            let kind = c.kind(id);
            if self.tool.picks().len() == 1 && hits.list.len() > 1 {
                // hit with something else it is not given back
                return Outcome::Ignored;
            }
            return self
                .tool
                .set_attachment_pick(Pick::Object { label, kind }, region);
        }
        Outcome::Ignored
    }

    fn attach_detach_drag(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        hits: &PressHits,
        point: Id,
    ) -> Outcome {
        use geo_kernel::algo::path::PathDef;
        use geo_kernel::Def;

        let c = self.wb.construction();
        let label = c.label(point).to_owned();
        let attached = match c.def(point) {
            Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => Some(path),
            Def::Path(PathDef::InRegion { region }) => Some(region),
            Def::FreePoint { .. } => None,
            _ => return Outcome::Ignored,
        };
        let constraint = self.constraint_at(hits, t, pos);
        // A point that left its path or region, or reached a path, and
        // has dependents is replaced by the point it is released on
        // (`attachDetach`: `Construction.replace(movedGeoPoint, hit)`).
        let leaves = match attached {
            Some(on) => constraint.is_none_or(|(id, _)| id != on),
            None => constraint.is_some(),
        };
        if leaves && c.direct_dependents(point).next().is_some() {
            let others = hits.of(|hit| hit.id != point && hit.kind == Kind::Point);
            let target = self.choose(&others);
            if let Some(target) = target {
                let label = c.label(target).to_owned();
                if self.wb.merge_point(point, target) {
                    self.tool.reset();
                    return Outcome::Select(label);
                }
                return Outcome::Ignored;
            }
        }
        if let Some((id, region)) = constraint {
            if Some(id) != attached {
                let target = c.label(id).to_owned();
                return self.attach_to(t, pos, &label, &target, region);
            }
        } else if attached.is_some() {
            let (x, y) = t.screen_to_world(pos.0, pos.1);
            self.tool.reset();
            return Outcome::Run(vec![format!("{label} = $point({x}, {y})")]);
        }
        Outcome::Ignored
    }

    fn attach_to(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        point: &str,
        target: &str,
        region: bool,
    ) -> Outcome {
        let command = if region { "PointIn" } else { "Point" };
        let line = format!("{point} = {command}({target})");
        let (x, y) = t.screen_to_world(pos.0, pos.1);
        // a free point the kernel cannot attach in place is attached by
        // building the construction again (`Construction.replace`)
        if let Err(error) = self.wb.run_tool_lines(std::slice::from_ref(&line)) {
            if self.wb.redefine_rebuilding(&line, error).is_err() {
                return Outcome::Ignored;
            }
        }
        let id = self
            .wb
            .construction()
            .id(point)
            .expect("point identity is preserved");
        self.wb.move_pending_point(id, x, y);
        self.tool.reset();
        self.tool.remember_attachment(pos);
        Outcome::Select(point.to_owned())
    }

    fn tool_pick_kind(&self, id: Id) -> Kind {
        let c = self.wb.construction();
        let kind = c.kind(id);
        if self.tool.tool() != Tool::Compasses {
            return kind;
        }
        let circular = match kind {
            Kind::Conic => c
                .conic(id)
                .is_some_and(|d| d.ty == geo_kernel::ConicType::Circle),
            Kind::Arc | Kind::Sector => c
                .arc(id)
                .is_some_and(|part| part.conic.ty == geo_kernel::ConicType::Circle),
            _ => false,
        };
        if circular {
            Kind::Circle
        } else {
            kind
        }
    }

    /// Runs the leading `Rename(old, "new")` lines of `outcome` within the
    /// tool use (`GeoElement.setLabel` moving an object off a label the
    /// tool takes), so that the tool's step undoes them too. False when a
    /// rename fails.
    fn take_labels_for(&mut self, outcome: &mut Outcome) -> bool {
        let Outcome::Run(lines) = outcome else {
            return true;
        };
        let count = lines
            .iter()
            .take_while(|line| line.starts_with("Rename("))
            .count();
        if count == 0 {
            return true;
        }
        self.wb.begin_tool_use();
        for line in lines.drain(..count) {
            let Some(("Rename", args)) = geo_kernel::script::split_call(&line) else {
                return false;
            };
            let [from, to] = args.as_slice() else {
                return false;
            };
            let to = to.trim().trim_matches('"');
            if self.wb.rename(from.trim(), to).is_err() {
                return false;
            }
        }
        true
    }

    /// Whether the object can participate in the active tool's next pick.
    pub fn accepts_tool_hit(&self, id: Id) -> bool {
        let c = self.wb.construction();
        let tool = self.tool.tool();
        if tool == Tool::MoveRotate {
            return match self
                .rotation_center
                .as_deref()
                .and_then(|label| c.id(label))
            {
                Some(center) => id == center || interact::can_rotate(c, id, center),
                None => c.kind(id) == Kind::Point,
            };
        }
        // its ends take the place of a point picked before
        if tool == Tool::AngleFixed && c.kind(id) == Kind::Segment {
            return true;
        }
        if matches!(tool, Tool::PointOnObject | Tool::AttachDetach)
            && (is_path(c, id) || matches!(c.kind(id), Kind::Polygon | Kind::Function))
        {
            return true;
        }
        if tool == Tool::AttachDetach {
            return c.kind(id) == Kind::Point && interact::movable(c, id);
        }
        if tool == Tool::Locus {
            let point = c.kind(id) == Kind::Point && !c.def(id).is_free();
            let on_path = |id| {
                matches!(
                    c.def(id),
                    geo_kernel::Def::Path(
                        geo_kernel::algo::path::PathDef::On { .. }
                            | geo_kernel::algo::path::PathDef::OnParam { .. }
                    )
                )
            };
            let driver = on_path(id) || c.has_slider_bounds(id);
            let possible = match self
                .tool
                .picks()
                .first()
                .and_then(|pick| c.id(pick.label()))
            {
                Some(first) if on_path(first) || c.has_slider_bounds(first) => {
                    point && !on_path(id)
                }
                Some(_) => driver,
                None => point || driver,
            };
            if !possible {
                return false;
            }
        }
        self.tool
            .accepts_object(self.wb.construction().label(id), self.tool_pick_kind(id))
    }

    /// One click of a construction tool at `pos`, with the picks it allows.
    fn tool_click(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
        step: Step,
    ) -> Outcome {
        self.click_on(&self.tool_hits(t, pos, reach), t, pos, step)
    }

    /// The click on `hits`.
    fn click_on(
        &mut self,
        hits: &PressHits,
        t: &ViewTransform,
        pos: (f64, f64),
        step: Step,
    ) -> Outcome {
        let tool = self.tool.tool();
        if let Tool::Custom(uid) = tool {
            // the document may have lost or changed the tool
            if self.wb.custom_tool_by_uid(uid).as_ref() != self.tool.custom() {
                self.select_tool(tool);
                return Outcome::Ignored;
            }
        }
        if self.tool.asking().is_some() {
            return Outcome::Ignored;
        }
        let at = t.screen_to_world(pos.0, pos.1);
        if tool == Tool::AttachDetach {
            let outcome = self.attach_detach_click(t, pos, hits);
            self.apply_outcome(outcome.clone());
            return outcome;
        }
        if tool == Tool::Distance {
            return self.distance_click(hits, at);
        }
        let only_lists = hits.list.iter().all(|hit| hit.kind == Kind::List);
        if hits.refused && only_lists && matches!(tool, Tool::PointOnObject | Tool::RigidPolygon) {
            return Outcome::Ignored;
        }
        let new_point = (step != Step::Release && self.places_point(hits))
            .then(|| self.new_point(hits, t, pos));
        let is_hit = new_point
            .as_ref()
            .is_some_and(|point| step == Step::Drag || self.hits_new_point(point, hits, t, pos));
        // a rotation that has its centre makes the point and does not take it
        let accepts_new_point = self.tool.accepts_new_point() && !self.tool.is_centered();
        let makes_only = matches!(
            tool,
            Tool::Point | Tool::PointOnObject | Tool::ComplexNumber
        );
        let takes_new_point = new_point.is_some() && accepts_new_point && (is_hit || makes_only);
        let mut placed = Outcome::Ignored;
        if let Some(point) = new_point.as_ref().filter(|_| !takes_new_point) {
            // the tool goes on without the point
            let c = self.wb.construction();
            placed = self.tool.place_only(point, &|label| c.id(label).is_some());
            // it belongs to the use of the tool
            self.apply_pick(placed.clone());
        }
        let mut taken = Vec::new();
        if !takes_new_point {
            taken = self.takes(hits, is_hit);
        }
        if tool == Tool::Translate && !(hits.list.is_empty() && new_point.is_none()) {
            // `translateByVector` counts an object, a polygon, a list, a vector
            let c = self.wb.construction();
            let counts = |id: &Id| c.kind(*id) != Kind::Point || self.tool.picks().is_empty();
            let area = hits.has(Kind::Polygon) || hits.has(Kind::List);
            if !area && !taken.iter().any(counts) {
                self.tool.look_for_vector();
            }
        }
        if tool == Tool::Intersect {
            let (id, pair) = self.cuts_at(hits);
            taken = id.into_iter().collect();
            if let Some((a, b)) = pair {
                if self.tool.picks().is_empty() {
                    let outcome = self.intersect_crossing(t, pos, (a, b));
                    self.apply_outcome(outcome.clone());
                    return outcome;
                }
                if !self.is_picked(a) {
                    let pick = self.pick_of(a);
                    self.tool.keep_only(pick);
                }
                taken = vec![b];
            }
        }
        let id = taken.pop();
        // a custom tool can ask for a number without a pick
        let asks = matches!(tool, Tool::Custom(_)) && !accepts_new_point;
        if id.is_none() && !takes_new_point && !asks {
            return placed;
        }
        let c = self.wb.construction();
        let analysis = matches!(tool, Tool::Extremum | Tool::Roots);
        let accepts = |id| self.accepts_tool_hit(id);
        let alone = id.filter(|_| self.tool.picks().is_empty());
        if let Some(outcome) =
            alone.and_then(|id| crate::tools::measure::single_pick(c, tool, id, at))
        {
            self.tool.reset();
            self.apply_outcome(outcome.clone());
            self.select_only(None);
            return outcome;
        }
        if let Some(polygon) = id.filter(|&id| tool == Tool::Area && c.kind(id) == Kind::Polygon) {
            let mut outcome = polygon_area(c, polygon, at, false);
            if !self.take_labels_for(&mut outcome) {
                return Outcome::Ignored;
            }
            self.apply_outcome(outcome.clone());
            if matches!(outcome, Outcome::Run(_)) {
                self.select_only(None);
            }
            return outcome;
        }
        let picks = self.tool.picks();
        if let Some(id) = id {
            // a conic that is no circle ends these tools
            let ends = match tool {
                Tool::Compasses => matches!(picks, [] | [_]),
                Tool::ReflectCircle => !picks.is_empty(),
                _ => false,
            };
            if ends && is_conic(c.kind(id)) && !accepts(id) {
                self.tool.reset();
                self.apply_outcome(Outcome::SelectionChanged);
                return Outcome::SelectionChanged;
            }
            if !accepts(id) {
                // the kernel or the tool cannot use it
                return placed;
            }
            if tool == Tool::AngleFixed && c.kind(id) == Kind::Segment {
                self.tool.reset();
                let Some((start, end)) = c.side_endpoints(id) else {
                    let outcome =
                        self.tool
                            .click(Some((c.label(id), Kind::Segment)), (0.0, 0.0), &|label| {
                                c.id(label).is_some()
                            });
                    if matches!(outcome, Outcome::AskNumber(_)) {
                        self.apply_outcome(outcome.clone());
                        return outcome;
                    }
                    return Outcome::Ignored;
                };
                for point in [end, start] {
                    let outcome = self.tool.click(
                        Some((c.label(point), Kind::Point)),
                        (0.0, 0.0),
                        &|label| c.id(label).is_some(),
                    );
                    if matches!(outcome, Outcome::AskNumber(_)) {
                        self.apply_outcome(outcome.clone());
                        return outcome;
                    }
                }
                return Outcome::Ignored;
            }
            if tool == Tool::RigidPolygon
                && c.kind(id) == Kind::Polygon
                && (!picks.is_empty() || rigid_copy_size(c, id).is_none())
            {
                return Outcome::Ignored;
            }
            if matches!(tool, Tool::VectorPolygon | Tool::RigidPolygon)
                && !picks.is_empty()
                && c.kind(id) == Kind::Point
                && picks
                    .first()
                    .is_some_and(|first| first.label() != c.label(id))
                && !self.wb.can_redefine_vertex(id)
            {
                return Outcome::Ignored;
            }
            if tool == Tool::VectorPolygon
                && !picks.is_empty()
                && !matches!(c.kind(id), Kind::Point | Kind::Polygon)
            {
                return Outcome::Ignored;
            }
        }
        if tool == Tool::Locus
            && id.is_some_and(|id| !crate::tools::locus_pick_is_valid(c, picks.first(), id))
        {
            return Outcome::Ignored;
        }
        let hit = id.map(|id| (c.label(id).to_owned(), self.tool_pick_kind(id)));
        // what the click takes besides, before it
        for id in taken {
            let pick = self.pick_of(id);
            self.tool.add_pick(pick);
        }
        let new_point = new_point
            .filter(|_| takes_new_point)
            .unwrap_or(NewPoint::Free(0.0, 0.0));
        let c = self.wb.construction();
        let label_probes = std::cell::Cell::new(0);
        let is_taken = |label: &str| {
            let used = label_probes.get();
            if analysis {
                label_probes.set(used + 1);
            }
            (!analysis || used < ANALYSIS_LABEL_WORK) && c.id(label).is_some()
        };
        let mut outcome = self.tool.click_with(
            hit.as_ref().map(|(l, k)| (l.as_str(), *k)),
            &new_point,
            &is_taken,
        );
        if let Outcome::VectorPolygon { copy_offset, .. } = &mut outcome {
            *copy_offset = t.view().xmax / 15.0;
        }
        if analysis {
            if label_probes.get() > ANALYSIS_LABEL_WORK {
                return Outcome::Ignored;
            }
            if let Outcome::Run(lines) = &mut outcome {
                let (_, rhs) = lines[0]
                    .split_once(" = ")
                    .expect("tool recipe is an assignment");
                let slots = if hit.as_ref().is_some_and(|&(_, kind)| is_conic(kind)) {
                    geo_kernel::script::initial_output_slots(c, rhs)
                } else {
                    geo_kernel::script::multi_output_count(c, rhs)
                        .and_then(Result::ok)
                        .map(|count| vec![true; count])
                };
                if let Some(slots) = slots.filter(|slots| slots.len() > 1) {
                    let mut free_labels = crate::labels::free_point_labels(is_taken);
                    let names = slots
                        .into_iter()
                        .map(|named| {
                            if named {
                                free_labels.next().expect("point labels")
                            } else {
                                String::new()
                            }
                        })
                        .collect::<Vec<_>>();
                    if label_probes.get() > ANALYSIS_LABEL_WORK {
                        return Outcome::Ignored;
                    }
                    lines[0] = format!("{{{}}} = {rhs}", names.join(", "));
                }
            }
        }
        if tool == Tool::ReflectCircle {
            invert_ray_points(&self.wb, &mut outcome);
        }
        if let (Tool::Tangents | Tool::AngleBisector | Tool::Intersect, Outcome::Run(lines)) =
            (tool, &mut outcome)
        {
            let kind = if tool == Tool::Intersect {
                Kind::Point
            } else {
                Kind::Line
            };
            label_each_output(c, lines, kind, &is_taken);
        }
        if let (Tool::Intersect, Outcome::Run(lines)) = (tool, &mut outcome) {
            let at = t.screen_to_world(pos.0, pos.1);
            for line in lines {
                let Some((label, rhs)) = line.split_once(" = ") else {
                    continue;
                };
                if let Some(seeded) = self.crossing_from_pointer(rhs, t, at) {
                    *line = format!("{label} = {seeded}");
                }
            }
        }
        if let Outcome::RigidCopy(label) = outcome {
            let c = self.wb.construction();
            let Some(size) = c.id(&label).and_then(|id| rigid_copy_size(c, id)) else {
                return Outcome::Ignored;
            };
            let name = crate::labels::polygon_label(size, |candidate| c.id(candidate).is_some());
            let offset = t.view().xmax / 15.0;
            outcome = Outcome::Run(vec![format!(
                "{name} = RigidPolygon({label}, {offset}, {})",
                -offset
            )]);
        }
        let shown = outcome.clone();
        self.apply_outcome(outcome);
        shown
    }

    /// A press of a construction tool (one that builds from picks) at `pos`
    /// in the area, in the view `t` the user saw. Picks at once, except the
    /// second point of a drag-creating tool, which waits for the release.
    pub fn press_tool(&mut self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> ToolPress {
        // it was about the use before, whether or not the tool takes the press
        self.drop_undefined_result_notice();
        let tool = self.tool.tool();
        let mut press = ToolPress {
            at: pos,
            deferred: false,
            acted: false,
            point: None,
            made: false,
            attachment: None,
            beside: None,
            radius_center: None,
            empty: false,
            last: pos,
            moves: 0,
            dragged: false,
        };
        if self.tool.takes_selection_rectangle() && self.tool_hits(t, pos, reach).list.is_empty() {
            press.empty = true;
            press.deferred = true;
            return press;
        }
        if tool == Tool::CircleRadius
            && self.tool.picks().is_empty()
            && self.tool.asking().is_none()
        {
            // `switchModeForMousePressed`: a press on a point only marks the
            // centre (`firstSelectedPoint`) and starts the preview.
            let hits = self.tool_hits(t, pos, reach);
            press.radius_center = self.choose(&hits.of(|hit| hit.kind == Kind::Point));
            if press.radius_center.is_some() {
                press.deferred = true;
                press.acted = true;
                return press;
            }
        }
        if tool == Tool::AttachDetach {
            self.tool.observe_attachment_pointer(pos);
            if self.tool.attachment_at(pos) {
                // A replacement under the same pointer position does not
                // become a new detach hit until that pointer moves.
                press.acted = true;
                return press;
            }
            let c = self.wb.construction();
            let hits = self.tool_hits(t, pos, reach);
            let movable = |hit: &Hit| hit.kind == Kind::Point && interact::movable(c, hit.id);
            press.attachment = self.choose(&hits.of(movable));
            // anything else is picked at the release
            press.deferred = press.attachment.is_none();
            press.acted = !hits.list.is_empty();
            return press;
        }
        if creates_by_drag(tool) && self.tool.picks().len() == 1 && self.tool.asking().is_none() {
            press.deferred = true;
            press.acted = true;
            return press;
        }
        let makes_only = matches!(
            tool,
            Tool::Point | Tool::PointOnObject | Tool::ComplexNumber
        );
        if !makes_only && !creates_by_drag(tool) {
            let hits = self.tool_hits(t, pos, reach);
            if !self.places_point(&hits) {
                // only a new point is made at once: an object is picked at
                // the release (`wrapMouseReleased`: `processMode`)
                press.deferred = true;
                press.acted = !hits.list.is_empty();
                return press;
            }
        }
        let before = self.wb.construction().len();
        let outcome = self.tool_click(t, pos, reach, Step::Press);
        press.acted = !matches!(outcome, Outcome::Ignored);
        if makes_only {
            let c = self.wb.construction();
            press.made = c.len() > before;
            press.point = match outcome {
                // Only a placement that succeeded made the last object.
                Outcome::Place { .. } if press.made => c.ids().last(),
                Outcome::Select(label) => c.id(&label),
                _ => None,
            }
            .filter(|&id| interact::movable(c, id));
        } else if self.wb.construction().len() == before + 1 {
            let point = self.wb.construction().ids().last();
            press.beside = point.filter(|&id| !self.is_picked(id));
        }
        press
    }

    pub fn observe_tool_pointer(&mut self, pos: (f64, f64)) {
        if self.tool.tool() == Tool::AttachDetach {
            self.tool.observe_attachment_pointer(pos);
        }
        if let Some(press) = &mut self.tool_press {
            press.observe(pos, f64::from(self.metrics.drag_threshold));
        }
    }

    /// The release that ends a construction tool's press, at `pos` in the
    /// area (`t` the view now). A drag-creating tool holding its first point
    /// picks here when the press waited for the release, or when the
    /// pointer went beyond the point selection distance from the press
    /// (`withinPointSelectionDistance`, Euclidean, threshold + 12 px)
    /// (`EuclidianController.wrapMouseReleased`).
    pub fn release_tool(
        &mut self,
        press: ToolPress,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) {
        if self.tool.tool() == Tool::AttachDetach {
            if let Some(point) = press.attachment {
                let distance = (pos.0 - press.at.0).hypot(pos.1 - press.at.1);
                if distance <= reach.threshold {
                    self.tool_click(t, pos, reach, Step::Press);
                } else {
                    let hits = self.tool_hits(t, pos, reach);
                    let outcome = self.attach_detach_drag(t, pos, &hits, point);
                    self.apply_outcome(outcome);
                }
            } else if press.deferred {
                self.release_waiting(press, t, pos, reach);
            }
            return;
        }
        if let Some(center) = press.radius_center {
            let distance = (pos.0 - press.at.0).hypot(pos.1 - press.at.1);
            if distance < reach.threshold + reach.point_min {
                self.tool_click(t, press.at, reach, Step::Press);
            } else {
                let outcome = self.drag_radius_circle(t, center, pos);
                self.apply_outcome(outcome);
            }
            return;
        }
        if !creates_by_drag(self.tool.tool()) {
            self.release_waiting(press, t, pos, reach);
            return;
        }
        if self.tool.picks().len() != 1 {
            return;
        }
        let distance = (pos.0 - press.at.0).hypot(pos.1 - press.at.1);
        if distance < reach.threshold + reach.point_min {
            // on the first point nothing happens, whatever else is hit
            let mut hits = self.press_hits(t, pos, reach).list.into_iter();
            if press.deferred && !hits.any(|hit| self.is_picked(hit.id)) {
                self.tool_click(t, pos, reach, Step::Press);
            }
        } else if !press.deferred || !self.draw_to_dragged(press.at, t, pos, reach) {
            // a polygon stays among the hits here
            let hits = self.press_hits(t, pos, reach);
            self.click_on(&hits, t, pos, Step::Drag);
        }
    }

    /// A drag with one point picked has moved the point that its press at
    /// `from` made (`movePointWithOffset`); the tool takes what is under the
    /// pointer now, the new point if that is nothing. Where no point is hit,
    /// as the new one is held by its path or its crossing, it goes on from
    /// the first point to another one that it makes there
    /// (`wrapMouseReleased`). False when the press made none.
    fn draw_to_dragged(
        &mut self,
        from: (f64, f64),
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) -> bool {
        let hits = self.tool_hits(t, from, reach);
        if !self.places_point(&hits) {
            return false;
        }
        let mut point = self.new_point(&hits, t, from);
        let to = self
            .snap(t.xscale(), t.yscale())
            .apply(t.screen_to_world(pos.0, pos.1));
        if let NewPoint::Free(x, y)
        | NewPoint::OnPath { x, y, .. }
        | NewPoint::InRegion { x, y, .. } = &mut point
        {
            (*x, *y) = to;
        }
        let c = self.wb.construction();
        let before = c.len();
        let placed = self.tool.place_only(&point, &|label| c.id(label).is_some());
        self.apply_pick(placed);
        if !matches!(point, NewPoint::Crossing { .. }) {
            self.wb.store_tool_drag();
        }
        let Some(made) = self.wb.construction().ids_from(before).last() else {
            return true;
        };
        let mut hits = self.tool_hits(t, pos, reach);
        if hits.list.is_empty() {
            hits.list.push(Hit {
                id: made,
                kind: Kind::Point,
                inside: false,
                axis: false,
            });
        }
        let first = self.tool.picks().to_vec();
        self.click_on(&hits, t, pos, Step::Release);
        let hits = self.press_hits(t, pos, reach);
        if !hits.has(Kind::Point) && !matches!(point, NewPoint::Free(..)) {
            if self.tool.picks().is_empty() {
                first.into_iter().for_each(|pick| self.tool.add_pick(pick));
            }
            self.click_on(&hits, t, pos, Step::Drag);
        }
        true
    }

    /// The release of a press that waits for it: a click picks what is under
    /// the pointer now. A drag from an object does too, but gives back every
    /// pick where the tool has a selection rectangle, which does not start
    /// on an object (`processSelectionRectangle`: `clearSelections`). A drag
    /// from empty space has pulled the rectangle or moved the view.
    fn release_waiting(
        &mut self,
        press: ToolPress,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) {
        let dragged = press.is_drag(pos, f64::from(self.metrics.drag_threshold));
        let transforms = self.tool.takes_selection_rectangle();
        if !press.deferred {
            if let Some(point) = press.beside.filter(|_| dragged) {
                self.take_dragged(point, t, pos, reach);
            }
        } else if !dragged {
            // a transformation makes its point at the release
            let step = if transforms {
                Step::Press
            } else {
                Step::Release
            };
            self.tool_click(t, pos, reach, step);
        } else if press.acted {
            if transforms || matches!(self.tool.tool(), Tool::FitLine | Tool::Relation) {
                self.tool.reset();
            } else {
                self.tool_click(t, pos, reach, Step::Release);
            }
        }
    }

    /// The drag has moved the new `point` along its path: the tool takes what
    /// is under the pointer by now, the point too if its path is, or if
    /// nothing is (`addPointCreatedForMouseReleased`).
    fn take_dragged(&mut self, point: Id, t: &ViewTransform, pos: (f64, f64), reach: &Reach) {
        use geo_kernel::algo::path::PathDef;
        let mut hits = self.tool_hits(t, pos, reach);
        hits.list.retain(|hit| hit.id != point);
        let c = self.wb.construction();
        let (x, y) = t.screen_to_world(pos.0, pos.1);
        let moved = match c.def(point) {
            geo_kernel::Def::Path(PathDef::On { path }) => {
                let path = c.label(path).to_owned();
                NewPoint::OnPath { path, x, y }
            }
            _ => NewPoint::Free(x, y),
        };
        if self.hits_new_point(&moved, &hits, t, pos) {
            hits.list.push(Hit {
                id: point,
                kind: Kind::Point,
                inside: false,
                axis: false,
            });
        }
        self.click_on(&hits, t, pos, Step::Release);
    }

    /// The circle a drag of the circle with radius tool makes from the
    /// centre it pressed to the release point (`wrapMouseReleased`,
    /// `MODE_CIRCLE_POINT_RADIUS`): the radius is that distance, a number
    /// of its own, and the circle one undo step.
    fn drag_radius_circle(&mut self, t: &ViewTransform, center: Id, pos: (f64, f64)) -> Outcome {
        let c = self.wb.construction();
        let Value::Point { x, y } = c.value(center) else {
            return Outcome::Ignored;
        };
        let (px, py) = t.screen_to_world(pos.0, pos.1);
        let radius = (x - px).hypot(y - py);
        if !radius.is_finite() {
            return Outcome::Ignored;
        }
        let label = crate::labels::next_label(Kind::Circle, |l| c.id(l).is_some());
        self.tool.reset();
        Outcome::Run(vec![format!(
            "{label} = Circle({}, {radius})",
            c.label(center)
        )])
    }

    /// The centre and the pointer of the preview circle of a drag of the
    /// circle with radius tool, once the pointer left the point selection
    /// distance (`circleRadiusDrag`).
    pub fn radius_drag_preview(&self, pointer: (f64, f64), reach: &Reach) -> Option<(f64, f64)> {
        let press = self.tool_press.as_ref()?;
        let center = press.radius_center?;
        let distance = (pointer.0 - press.at.0).hypot(pointer.1 - press.at.1);
        if distance < reach.threshold + reach.point_min {
            return None;
        }
        match self.wb.construction().value(center) {
            Value::Point { x, y } => Some((x, y)),
            _ => None,
        }
    }

    /// Ends the selection rectangle `selection` of the fit line tool at its
    /// release (`processSelectionRectangle`, `MODE_FITLINE`): the line of
    /// the one list it encloses alone, else of the points left by
    /// [`Self::rectangle_points`]; fewer than two points make nothing.
    /// What clicks picked before goes (`clearSelections`), and the line is
    /// one undo step. `fitLine` takes a list among the hits first
    /// (`addSelectedList(hits, 1, ..)`), and at most `MAX_FIT_LINE_POINTS`
    /// points (`addSelectedPoint(hits, 999, ..)`): with more, one of them
    /// is picked (`chooseGeo`) and the tool waits for a second.
    pub fn fit_line_rectangle(&mut self, t: &ViewTransform, selection: &Selection) {
        let c = self.wb.construction();
        let enclosed = self.enclosed(t, selection);
        let mut hits = match enclosed[..] {
            [list]
                if c.kind(list) == Kind::List
                    && rectangle::point_list_encloses(
                        c,
                        &self.wb.palette(),
                        list,
                        t,
                        selection.bounds(),
                    ) =>
            {
                enclosed
            }
            _ => self.rectangle_points(enclosed),
        };
        if let Some(&list) = hits.iter().find(|&&id| c.kind(id) == Kind::List) {
            hits = vec![list];
        } else {
            hits.retain(|&id| c.kind(id) == Kind::Point);
        }
        let pick = |id: Id| Pick::Object {
            label: c.label(id).to_owned(),
            kind: c.kind(id),
        };
        if hits.len() > MAX_FIT_LINE_POINTS {
            let chosen = choose_point(c, &hits);
            self.tool.keep_only(pick(chosen));
            return;
        }
        let picks = hits.into_iter().map(pick).collect();
        let outcome = self
            .tool
            .finish_rectangle(picks, &|label| c.id(label).is_some());
        self.apply_outcome(outcome);
    }

    /// The relation tool's selection rectangle (`processSelectionRectangle`,
    /// `MODE_RELATION`): of what [`Self::rectangle_points`] leaves, the
    /// relation takes the first four of the top hits, two at least
    /// (`relation`: `addSelectedGeo(hits, 4)`).
    pub fn relation_rectangle(&mut self, t: &ViewTransform, selection: &Selection) {
        let c = self.wb.construction();
        let mut hits = self.rectangle_points(self.enclosed(t, selection));
        // `Hits.getTopHits`: the points, when there are any
        if hits.iter().any(|&id| c.kind(id) == Kind::Point) {
            hits.retain(|&id| c.kind(id) == Kind::Point);
        }
        hits.truncate(4);
        if hits.len() < 2 {
            return;
        }
        let labels = hits.iter().map(|&id| c.label(id).to_owned()).collect();
        self.tool.reset();
        self.apply_outcome(Outcome::Relation(labels));
    }

    /// What the fit line and relation tools keep of the objects `hits` a
    /// selection rectangle encloses (`processSelectionRectangle`): the loop
    /// that removes the objects that are not points also skips the object
    /// after each one it removes; fewer than two objects left make nothing;
    /// else the points that a segment, a ray, an arc, a polyline or a
    /// polygon among them is made of go, and the sides of an enclosed
    /// polygon (`removeParentPoints`).
    fn rectangle_points(&self, mut hits: Vec<Id>) -> Vec<Id> {
        let c = self.wb.construction();
        let mut i = 0;
        while i < hits.len() {
            if c.kind(hits[i]) != Kind::Point {
                hits.remove(i);
            }
            i += 1;
        }
        if hits.len() < 2 {
            return Vec::new();
        }
        let parents: Vec<Id> = hits
            .iter()
            .flat_map(|&id| match c.kind(id) {
                Kind::Segment
                | Kind::Ray
                | Kind::Arc
                | Kind::Sector
                | Kind::PolyLine
                | Kind::Polygon => c.inputs(id).filter(|&p| c.kind(p) == Kind::Point).collect(),
                _ => Vec::new(),
            })
            .collect();
        let polygons: Vec<Id> = hits
            .iter()
            .copied()
            .filter(|&id| c.kind(id) == Kind::Polygon)
            .collect();
        hits.retain(|&id| {
            !parents.contains(&id)
                && !self
                    .wb
                    .polygon_of_side(id)
                    .is_some_and(|p| polygons.contains(&p))
        });
        hits
    }

    /// What a selection rectangle holds (`HitDetector.setHits(rect)`):
    /// every drawn object that lies inside it, in drawing order.
    fn enclosed(&self, t: &ViewTransform, selection: &Selection) -> Vec<Id> {
        let c = self.wb.construction();
        let palette = self.wb.palette();
        let bounds = selection.bounds();
        // Only the vertices of other objects are paid for; one that is too
        // large to read counts as outside.
        let mut work = MAX_RECTANGLE_VERTICES;
        let mut hits: Vec<Id> = c
            .ids()
            .filter(|&id| {
                self.wb.is_drawn(id)
                    && rectangle::encloses(c, &palette, id, t, bounds, &mut work) == Some(true)
            })
            .collect();
        hits.sort_unstable_by_key(|&id| c.drawing_order(id));
        hits
    }

    /// The move tool's selection rectangle (`processSelectionRectangle`,
    /// its default branch): selects what lies inside, and with Alt puts the
    /// labels as a list into the input row (`replaceInputSelection(" {A, B} ")`).
    pub fn move_rectangle(&mut self, t: &ViewTransform, selection: &Selection) {
        let mut ids = self.enclosed(t, selection);
        ids.retain(|&id| self.wb.selection_allowed(id));
        self.select_objects(&ids);
        // the default branch leaves the rectangle drawn, enclosing or not
        self.kept_rectangle = Some((*t, *selection));
        if ids.is_empty() || !self.press_alt {
            return;
        }
        let c = self.wb.construction();
        let labels: Vec<&str> = ids.iter().map(|&id| c.label(id)).collect();
        let list = format!("{{{}}}", labels.join(", "));
        self.insert_input(Some(list));
    }

    /// A tool chosen while the move tool's rectangle is still shown takes
    /// what it encloses (`setMode`: `usesSelectionRectangleAsInput`, then
    /// `processSelectionRectangle`): the fit line tool and the
    /// transformations but the inversion. The reference clears the plain
    /// selection before it reads it (`initNewMode`), so only the rectangle
    /// carries objects into a tool.
    pub(crate) fn take_kept_rectangle(
        &mut self,
        tool: Tool,
        t: &ViewTransform,
        selection: &Selection,
    ) {
        match tool {
            Tool::FitLine => self.fit_line_rectangle(t, selection),
            Tool::ReflectPoint
            | Tool::ReflectLine
            | Tool::Rotate
            | Tool::Translate
            | Tool::Dilate => self.transform_rectangle(t, selection),
            // the standard case selects what is inside (`setAppSelectedGeos`)
            Tool::CopyVisualStyle => {
                let ids = self.enclosed(t, selection);
                self.select_objects(&ids);
            }
            _ => {}
        }
    }

    /// A transformation tool's selection rectangle
    /// (`processSelectionRectangleForTransformations`): the transformable
    /// objects inside, without the points and sides of a polygon, segment
    /// or arc also inside (`removeParentPoints`), are selected and become
    /// the objects the next picks transform.
    pub fn transform_rectangle(&mut self, t: &ViewTransform, selection: &Selection) {
        let mut ids = self.enclosed(t, selection);
        let c = self.wb.construction();
        ids.retain(|&id| self.tool.transforms(c.kind(id)));
        let parents: Vec<Id> = ids
            .iter()
            .flat_map(|&id| parent_points(c, id, &ids))
            .collect();
        ids.retain(|id| !parents.contains(id));
        let picks: Vec<Pick> = ids
            .iter()
            .map(|&id| Pick::Object {
                label: c.label(id).to_owned(),
                kind: c.kind(id),
            })
            .collect();
        self.select_objects(&ids);
        self.tool.set_group(picks);
    }

    /// Where the free end of a tool's preview is drawn for the pointer at
    /// `pos` (in the area): on the point under the pointer, by the hit rule
    /// a click uses, else at the pointer (spec E6).
    pub fn preview_end(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> (f64, f64) {
        let c = self.wb.construction();
        hit::pick(c, t, pos, reach, None, |id| self.hittable(id))
            .filter(|&id| c.kind(id) == Kind::Point)
            .and_then(|id| match c.value(id) {
                Value::Point { x, y } => Some(t.world_to_screen(x, y)),
                _ => None,
            })
            .unwrap_or(pos)
    }

    /// One move of the eraser's stroke at `pos` in the area, for the objects
    /// that the square of `Workbench::eraser_size` around it meets
    /// (`HitDetector.setIntersectionHits`; a point by its drawn disc), as
    /// `ModeDeleteLocus.handleMouseDraggedForDelete` treats its hits:
    ///
    /// - a pen stroke loses what is under the square (`deletePartOfPenStroke`)
    ///   and is deleted only when nothing visible is left of it;
    /// - a drag that met a stroke before any other object takes strokes only
    ///   until the button goes up (`penDeleteMode`); one that met another
    ///   object first takes both (`objDeleteMode`);
    /// - a picture always stays (`hits.removeImages()`), though it counts as
    ///   the other object that a drag met first.
    ///
    /// Returns whether something was deleted or changed.
    pub fn erase_at(&mut self, t: &ViewTransform, pos: (f64, f64), point_radius: f64) -> bool {
        self.erase_with(t, pos, point_radius, false)
    }

    /// One move of the pen's eraser, the drag of the pen tool with the
    /// secondary button (`EuclidianPen.handleMouseDraggedForPenMode` for an
    /// `isErasingEvent`). It is `erase_at` with the reference's
    /// `forceOnlyStrokes` set: `handleMouseDraggedForDelete(e, true)` makes
    /// `onlyStrokes` true for every move, so each hit that is no pen stroke
    /// is removed from the hits before they are deleted, also when the drag
    /// met such an object first. Only pen strokes are cut or deleted.
    pub fn erase_strokes_at(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        point_radius: f64,
    ) -> bool {
        self.erase_with(t, pos, point_radius, true)
    }

    /// Whether the eraser can meet the object
    /// (`HitDetector.addIntersectionHits`).
    fn erases(&self, id: Id) -> bool {
        self.wb.is_drawn(id) && self.wb.selection_allowed(id)
    }

    /// `erase_at`, or `erase_strokes_at` when `force_only_strokes` is set
    /// (the second argument of `handleMouseDraggedForDelete`).
    fn erase_with(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        point_radius: f64,
        force_only_strokes: bool,
    ) -> bool {
        let size = self.wb.eraser_size();
        // the corner is half the size away in whole pixels
        let half = (size / 2.0).floor();
        self.eraser_square = Some((pos.0 - half, pos.1 - half));
        let reach = Reach {
            threshold: size / 2.0,
            retry: None,
            point_min: point_radius,
            mouse: size / 2.0,
        };
        // The square in the coordinates of the drawing, from its lower left
        // corner (`toRealWorldCoordX(rect.getX())`,
        // `toRealWorldCoordY(rect.getY() + rect.getHeight())`, the sides
        // times `getInvXscale()` and `getInvYscale()`).
        // Preserve the order of operations in EuclidianView. Converting
        // through the lower bounds of the view rounds shared edges in
        // opposite directions and leaves slivers between adjacent squares.
        let (x_zero, y_zero) = t.origin();
        let (inv_x, inv_y) = (t.xscale().recip(), t.yscale().recip());
        let square = [
            (pos.0 - half - x_zero) * inv_x,
            (y_zero - (pos.1 - half + size)) * inv_y,
            size * inv_x,
            size * inv_y,
        ];
        let c = self.wb.construction();
        let found = hit::hits(c, t, pos, &reach, |id| self.erases(id));
        let others = found.iter().any(|&id| c.stroke(id).is_none());
        // Names, because a deletion and a script renumber the objects.
        let found: Vec<(String, bool)> = found
            .iter()
            .filter(|&&id| c.image(id).is_none() && !c.label(id).is_empty())
            .map(|&id| (c.label(id).to_owned(), c.stroke(id).is_some()))
            .collect();
        let strokes = || found.iter().filter(|(_, stroke)| *stroke);
        // `updatePenDeleteMode` while the drag took nothing yet, then
        // `objDeleteMode` for another object unless strokes are taken.
        let mut mode = self.wb.rub_mode();
        if mode.is_none() && strokes().next().is_some() {
            mode = Some(RubMode::Strokes);
        }
        if mode != Some(RubMode::Strokes) && others {
            mode = Some(RubMode::Objects);
        }
        if let Some(mode) = mode {
            self.wb.set_rub_mode(mode);
        }
        // `onlyStrokes = forceOnlyStrokes || penDeleteMode`: the flags above
        // are kept as the reference keeps them, the pen only overrides what
        // they would let the move delete.
        let only_strokes = force_only_strokes || mode == Some(RubMode::Strokes);
        // The scripts of the hits run after the move: one of them may delete
        // or rename another hit, which stays in the step of the drag.
        let wait = self.wb.scripts_wait();
        self.wb.defer_scripts();
        // Every hit once for this move, as the reference goes over its hits
        // once for a mouse event: what is left of a stroke may still touch
        // the square and is not taken again before the next move.
        let mut changed = false;
        let mut gone: Vec<&str> = Vec::new();
        for (label, _) in strokes() {
            let Some(id) = self.wb.construction().id(label) else {
                continue;
            };
            match self.wb.rub_stroke(id, square) {
                Rubbed::Nothing => {}
                Rubbed::Part => changed = true,
                Rubbed::All => gone.push(label),
            }
        }
        // A stroke goes only when nothing was left of it.
        let doomed = found.iter().filter(|(label, stroke)| match stroke {
            true => gone.contains(&label.as_str()),
            false => !only_strokes,
        });
        for (label, _) in doomed {
            // a deletion takes dependents along
            let Some(id) = self.wb.construction().id(label) else {
                continue;
            };
            if self.delete_object(id) {
                changed = true;
            } else {
                self.wb.keep_fixed_cell(id);
            }
        }
        if !wait {
            self.wb.run_deferred_scripts();
        }
        changed
    }
}

/// The objects that `removeParentPoints` drops when `id` is selected with
/// them: the ends of a segment or ray, the points of an arc, the vertices of
/// a polyline, and the vertices and sides of a polygon.
fn parent_points<'a>(
    c: &'a geo_kernel::Construction,
    id: Id,
    among: &'a [Id],
) -> impl Iterator<Item = Id> + 'a {
    let kind = c.kind(id);
    let drops = matches!(
        kind,
        Kind::Segment | Kind::Ray | Kind::Arc | Kind::Sector | Kind::Polygon | Kind::PolyLine
    );
    among.iter().copied().filter(move |&other| {
        let made_by = |owner: Id| c.output_owner(other) == Some(owner);
        drops
            && other != id
            && match c.kind(other) {
                Kind::Point => c.inputs(id).any(|p| p == other) || made_by(id),
                Kind::Segment => kind == Kind::Polygon && made_by(id),
                _ => false,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interact;
    use crate::properties::Field;
    use crate::view::Camera;
    use crate::workbench::Workbench;
    use geo_kernel::algo::path::PathDef;
    use geo_kernel::kernel::Def;

    /// The origin at (400, 300), 50 pixels per unit.
    fn t() -> ViewTransform {
        Camera {
            cx: 0.0,
            cy: 0.0,
            xscale: 50.0,
            yscale: 50.0,
        }
        .transform(800.0, 600.0)
    }

    fn at(x: f64, y: f64) -> (f64, f64) {
        t().world_to_screen(x, y)
    }

    fn app(src: &str, tool: Tool) -> App {
        let mut app = App::new(Workbench::from_script(src).unwrap(), None);
        app.select_tool(tool);
        app
    }

    fn reach(app: &App) -> Reach {
        Reach::of(&app.metrics, false)
    }

    fn labels(app: &App) -> Vec<String> {
        let c = app.wb.construction();
        c.ids().map(|id| c.label(id).to_owned()).collect()
    }

    const CIRCLE_AND_LINE: &str =
        "O = (0, 0)\nP = (2, 0)\nc = Circle(O, P)\nQ = (-3, 1)\nR = (3, 1)\nf = Line(Q, R)\n";

    /// A new point where a circle and a line cross is their intersection,
    /// the one of the two nearer the pointer (spec E2,
    /// `getSingleIntersectionPoint`). Fails if new points were free.
    #[test]
    fn a_new_point_on_a_crossing_is_the_nearer_intersection() {
        let mut app = app(CIRCLE_AND_LINE, Tool::Point);
        let r = reach(&app);
        for x in [3f64.sqrt(), -(3f64.sqrt())] {
            let NewPoint::Crossing { line, hit } = app.new_point_at(&t(), at(x, 1.0), &r) else {
                panic!("not an intersection at {x}");
            };
            assert_eq!(hit.as_deref(), Some("A"), "{line}");
            let (_, crossing) = line.split_once(" = ").unwrap();
            let p = app.wb.probe_point(crossing).unwrap();
            assert!((p.0 - x).abs() < 1e-9 && (p.1 - 1.0).abs() < 1e-9, "{p:?}");
        }
    }

    /// On one path the new point is a point on it; the parallel line tool
    /// puts it there only once a line is picked, the angle tool never
    /// (spec E2, the per-mode cases of `getNewPoint`).
    #[test]
    fn new_points_go_on_paths_only_for_the_tools_that_allow_it() {
        let on_f = at(-2.5, 1.0);
        let mut app = app(CIRCLE_AND_LINE, Tool::Point);
        let r = reach(&app);
        assert!(matches!(
            app.new_point_at(&t(), on_f, &r),
            NewPoint::OnPath { path, .. } if path == "f"
        ));
        app.select_tool(Tool::Angle);
        assert!(matches!(
            app.new_point_at(&t(), on_f, &r),
            NewPoint::Free(..)
        ));
        app.select_tool(Tool::Parallel);
        assert!(matches!(
            app.new_point_at(&t(), on_f, &r),
            NewPoint::Free(..)
        ));
        let press = app.press_tool(&t(), on_f, &r);
        assert!(press.acted && app.tool.picks().is_empty());
        app.release_tool(press, &t(), on_f, &r);
        assert_eq!(app.tool.picks().len(), 1, "the line is picked");
        assert!(matches!(
            app.new_point_at(&t(), at(2f64.sqrt(), 2f64.sqrt()), &r),
            NewPoint::OnPath { path, .. } if path == "c"
        ));
    }

    /// The segment tool makes its first point when the button goes down
    /// and, after a drag, its second one where the button goes up (spec
    /// E1, E3); a release near the press makes nothing more, the next press
    /// waits for its release. Fails if a press picked nothing.
    #[test]
    fn the_segment_tool_picks_on_the_press_and_after_a_drag_on_the_release() {
        let mut app = app("", Tool::Segment);
        let r = reach(&app);
        let press = app.press_tool(&t(), at(-2.3, 1.7), &r);
        assert!(press.acted && !press.deferred);
        assert_eq!(labels(&app), ["A"]);
        app.release_tool(press, &t(), at(1.7, -1.3), &r);
        assert_eq!(labels(&app), ["A", "B", "f"]);
        assert!(app.wb.can_undo());
        app.wb.undo();
        assert!(labels(&app).is_empty(), "one undo step for the whole use");

        let press = app.press_tool(&t(), at(-2.3, 1.7), &r);
        let near = (press.at.0 + 5.0, press.at.1);
        app.release_tool(press, &t(), near, &r);
        assert_eq!(labels(&app), ["A"], "a click picks once");
        let press = app.press_tool(&t(), at(1.7, -1.3), &r);
        assert!(press.deferred);
        assert_eq!(labels(&app), ["A"]);
        app.release_tool(press, &t(), at(1.7, -1.3), &r);
        assert_eq!(labels(&app), ["A", "B", "f"]);
    }

    /// The point tool's press makes the point that a drag then moves, or
    /// takes an existing free one (spec E4).
    #[test]
    fn the_point_tools_press_holds_the_point_it_made_or_found() {
        let mut app = app("A = (1, 1)\n", Tool::Point);
        let r = reach(&app);
        let press = app.press_tool(&t(), at(-2.3, 1.7), &r);
        let c = app.wb.construction();
        assert_eq!(press.point, c.id("B"));
        let press = app.press_tool(&t(), at(1.0, 1.0), &r);
        assert_eq!(press.point, app.wb.construction().id("A"));
        assert_eq!(labels(&app), ["A", "B"]);
    }

    /// The complex number tool: a free point and one on a path are complex
    /// numbers, an intersection is an ordinary point, and an existing point
    /// is only selected. Each is one step that undo takes back.
    #[test]
    fn the_complex_number_tool_makes_complex_points() {
        use geo_kernel::algo::point::CoordMode;
        let mut app = app(
            "A = (0, 0)\nB = (4, 0)\nf = Segment(A, B)\ng = Line((1, 3), (3, 1))\nh = Line((1, 1), (3, 3))\n",
            Tool::ComplexNumber,
        );
        let before = labels(&app);
        let mode = |app: &App, label: &str| {
            let c = app.wb.construction();
            c.coordinate_mode(c.id(label).unwrap())
        };
        click_tool(&mut app, -2.0, 1.0);
        click_tool(&mut app, 1.0, 0.0);
        click_tool(&mut app, 2.0, 2.0);
        click_tool(&mut app, 4.0, 0.0);
        assert_eq!(labels(&app)[before.len()..], ["z_{1}", "z_{2}", "C"]);
        for label in ["z_{1}", "z_{2}"] {
            assert_eq!(mode(&app, label), Some(CoordMode::Complex), "{label}");
        }
        assert_eq!(mode(&app, "C"), None);
        assert_eq!(app.wb.undo_depth(), (3, 0));
        let text = app.wb.snapshot_text();
        for _ in 0..3 {
            assert!(app.undo());
        }
        assert_eq!(labels(&app), before);
        for _ in 0..3 {
            assert!(app.redo());
        }
        assert_eq!(app.wb.snapshot_text(), text);
        assert_eq!(mode(&app, "z_{2}"), Some(CoordMode::Complex));
    }

    /// The preview's free end jumps onto a point under the pointer, by the
    /// hit rule of a click, and stays at the pointer elsewhere (spec E6).
    /// Fails if the end followed the pointer only.
    #[test]
    fn the_preview_end_snaps_to_a_point_under_the_pointer() {
        let app = app("A = (1, 1)\nB = (-2, 1)\nf = Line(A, B)\n", Tool::Segment);
        let r = reach(&app);
        let a = at(1.0, 1.0);
        let near = (a.0 + 6.0, a.1 - 5.0);
        assert_eq!(app.preview_end(&t(), near, &r), a);
        let on_line = at(-0.5, 1.0);
        assert_eq!(app.preview_end(&t(), on_line, &r), on_line);
        let far = (a.0 + 40.0, a.1);
        assert_eq!(app.preview_end(&t(), far, &r), far);
    }

    /// A click on a non-circle conic puts the new point on it, as on a
    /// circle (`GeoConicND` is a path and the boundary hit is a path hit,
    /// `PATH_NO_FILL_HIT`); the point tool places it there and drags it
    /// along the conic.
    #[test]
    fn a_new_point_on_a_conic_is_a_point_on_it() {
        const SRC: &str = "F = (-2, 0)\nG = (2, 0)\nR = (0, 1.5)\nk = Ellipse(F, G, R)\n";
        let on_conic = at(1.5, 1.2);
        let mut app = app(SRC, Tool::Point);
        let r = reach(&app);
        assert!(matches!(
            app.new_point_at(&t(), on_conic, &r),
            NewPoint::OnPath { path, .. } if path == "k"
        ));
        let press = app.press_tool(&t(), on_conic, &r);
        let p = press.point.expect("the point was placed");
        let c = app.wb.construction();
        assert_eq!(
            c.def(p),
            Def::Path(PathDef::On {
                path: c.id("k").unwrap()
            })
        );
        assert!(interact::movable(c, p), "the point moves along its conic");
        let Value::Point { x, y } = c.value(p) else {
            panic!("the point is defined");
        };
        assert!(
            (x - 1.5).abs() < 1e-9 && (y - 1.2).abs() < 1e-9,
            "({x}, {y})"
        );
        // and a drag of it stays on the ellipse
        app.wb.move_point(p, 5.0, 5.0);
        let c = app.wb.construction();
        let Value::Point { x, y } = c.value(p) else {
            panic!("the point stays defined");
        };
        let d = c.conic(c.id("k").unwrap()).unwrap();
        let [a, b] = d.half_axes;
        let on = (x / a).hypot(y / b);
        assert!((on - 1.0).abs() < 1e-9, "({x}, {y}) is not on the ellipse");
    }

    /// A construction tool that makes its points on objects does so on a
    /// non-circle conic too: the first pick of the segment and polygon tools
    /// is a point on the conic (`new_points_on_objects` routes them all
    /// through the same path hit).
    #[test]
    fn the_segment_and_polygon_tools_pick_points_on_a_conic() {
        const SRC: &str = "F = (-2, 0)\nG = (2, 0)\nR = (0, 1.5)\nk = Ellipse(F, G, R)\n";
        for tool in [Tool::Segment, Tool::Polygon] {
            let mut app = app(SRC, tool);
            let r = reach(&app);
            let press = app.press_tool(&t(), at(1.5, 1.2), &r);
            assert!(press.acted && !press.deferred, "{tool:?}");
            let c = app.wb.construction();
            assert_eq!(
                c.def(c.id("A").expect("the pick made a point")),
                Def::Path(PathDef::On {
                    path: c.id("k").unwrap()
                }),
                "{tool:?}"
            );
        }
    }

    /// The eraser deletes what the square around the pointer meets, points
    /// by their drawn disc (spec E11).
    #[test]
    fn the_eraser_deletes_what_its_square_meets() {
        let src = "A = (0, 0)\nB = (4, 0)\nf = Segment(A, B)\nC = (0, 3)\n";
        let mut app = app(src, Tool::Delete);
        let (x, y) = at(2.0, 0.0);
        assert!(!app.erase_at(&t(), (x, y - 11.0), 5.0), "10 px is the edge");
        assert!(app.erase_at(&t(), (x, y - 9.0), 5.0));
        assert_eq!(labels(&app), ["A", "B", "C"]);
        let (x, y) = at(0.0, 3.0);
        assert!(app.erase_at(&t(), (x + 14.0, y), 5.0));
        assert_eq!(labels(&app), ["A", "B"]);
    }

    fn point(c: &geo_kernel::Construction, label: &str) -> (f64, f64) {
        let id = c.id(label).unwrap_or_else(|| panic!("missing {label}"));
        let Value::Point { x, y } = c.value(id) else {
            panic!("{label} is undefined")
        };
        (x, y)
    }

    fn click_tool(app: &mut App, x: f64, y: f64) {
        let reach = reach(app);
        let press = app.press_tool(&t(), at(x, y), &reach);
        app.release_tool(press, &t(), at(x, y), &reach);
    }

    #[test]
    fn inversion_of_a_vector_keeps_an_undefined_vector() {
        let mut app = app(
            "u = (4, 0)\nM = (5, 4)\nc = Circle(M, 2)",
            Tool::ReflectCircle,
        );
        assert!(app.wb.run_line("v = Reflect(u, c)").is_err());
        click_tool(&mut app, 2.0, 0.0);
        assert_eq!(app.tool.picks().len(), 1);
        click_tool(&mut app, 7.0, 4.0);
        let check = |wb: &crate::workbench::Workbench| {
            let c = wb.construction();
            let image = c.id("u'").unwrap();
            assert_eq!(c.kind(image), Kind::Vector);
            assert_eq!(c.value(image), Value::Undefined);
            assert_eq!(c.reads(image), [c.id("u").unwrap(), c.id("c").unwrap()]);
        };
        check(&app.wb);
        let mut reopened = crate::workbench::Workbench::default();
        reopened
            .load_bytes(&app.wb.export_ggb(None).unwrap(), "Inversion.ggb")
            .unwrap();
        check(&reopened);
        app.undo();
        assert!(app.wb.construction().id("u'").is_none());
        app.redo();
        check(&app.wb);
    }

    /// The intersect tool takes a curve and a line, names the line first
    /// (`intersectLineCurve`) and labels each crossing.
    #[test]
    fn intersect_takes_a_curve_and_a_line() {
        let mut app = app(
            "c = Curve(t, 0.25t^2 - 5, t, -6, 6)\nb: y = -4",
            Tool::Intersect,
        );
        click_tool(&mut app, 4.0, -1.0);
        assert_eq!(app.tool.picks().len(), 1, "the curve is picked");
        click_tool(&mut app, 7.0, -4.0);
        let c = app.wb.construction();
        assert_eq!(app.wb.definition("A"), Some("Intersect(b, c)"));
        assert_eq!(point(c, "A"), (-2.0, -4.0));
        assert_eq!(point(c, "B"), (2.0, -4.0));
    }

    fn answer_tool(app: &mut App, value: f64) {
        let outcome = app
            .tool
            .finish_number(value, &|label| app.wb.construction().id(label).is_some());
        app.apply_outcome(outcome);
    }

    /// The parallel and perpendicular tools take a function as the
    /// direction (`addSelectedFunction`): a linear one gives its slope.
    #[test]
    fn parallel_and_perpendicular_take_a_function() {
        for (tool, command) in [
            (Tool::Parallel, "Parallel"),
            (Tool::Perpendicular, "Perpendicular"),
        ] {
            let mut app = app("f(x) = 2x + 1\nA = (4, 2)", tool);
            click_tool(&mut app, 1.0, 3.0);
            click_tool(&mut app, 4.0, 2.0);
            let want = format!("{command}(A, f)");
            assert_eq!(app.wb.definition("g"), Some(want.as_str()), "{tool:?}");
            let c = app.wb.construction();
            let Value::Line { a, b, c: z } = c.value(c.id("g").unwrap()) else {
                panic!("not a line");
            };
            let slope = -a / b;
            let expected = if tool == Tool::Parallel { 2.0 } else { -0.5 };
            assert!((slope - expected).abs() < 1e-12, "{tool:?}: {slope}");
            assert!((a * 4.0 + b * 2.0 + z).abs() < 1e-9);
        }
    }

    /// The image of a function takes the next indexed form of its label
    /// (`Transform.transformedGeoLabel`), not a primed one.
    #[test]
    fn dilating_a_function_names_the_image_with_an_index() {
        let mut app = app("q(x) = 0.5x^2 - 4\nA = (1, 1)", Tool::Dilate);
        click_tool(&mut app, 0.0, -4.0);
        click_tool(&mut app, 1.0, 1.0);
        answer_tool(&mut app, 2.0);
        let image = app.wb.definition("q_1").map(str::to_owned);
        assert!(
            image
                .as_deref()
                .is_some_and(|d| d.starts_with("Dilate(q, ")),
            "{image:?} in {:?}",
            labels(&app)
        );
        assert!(app.wb.construction().id("q'").is_none());
    }

    #[test]
    fn tool_constraint_picks_keep_the_selected_path() {
        for (tool, script, x, y, point, carrier) in [
            (Tool::PointOnObject, "", 2.0, 0.0, "A", "xAxis"),
            (
                Tool::PointOnObject,
                "A = (0, 0)\nB = (4, 2)\nu = Vector(A, B)",
                2.0,
                1.0,
                "C",
                "u",
            ),
            (Tool::SegmentFixed, "f(x) = x^2", 1.0, 1.0, "A", "f"),
        ] {
            let mut app = app(script, tool);
            click_tool(&mut app, x, y);
            let c = app.wb.construction();
            assert_eq!(
                c.def(c.id(point).unwrap()),
                Def::Path(PathDef::On {
                    path: c.id(carrier).unwrap(),
                }),
                "{carrier}"
            );
        }
    }

    #[test]
    fn polygon_area_takes_the_anchor_label_from_the_point_holding_it() {
        // `GeoElement.setLabel` (`area_polygon_occupied_anchor_label`)
        let mut app = app(
            "A=(1,1)\nB=(5,1)\nC=(1,4)\np=Polygon(A,B,C)\nPointp=(0,0)",
            Tool::Area,
        );
        click_tool(&mut app, 2.0, 1.51);
        let c = app.wb.construction();
        let labels: Vec<_> = c.ids().map(|id| c.label(id).to_owned()).collect();
        assert_eq!(point(c, "Pointp_{1}"), (0.0, 0.0), "{labels:?}");
        let (x, y) = point(c, "Pointp");
        assert!((x - 2.0).abs() < 1e-9 && (y - 1.51).abs() < 1e-9);
        let text = c.id("Textp").unwrap();
        assert_eq!(
            c.text_position(text),
            Some(geo_kernel::kernel::text::TextPosition::Point(
                c.id("Pointp").unwrap()
            ))
        );
        assert_eq!(app.wb.undo_depth(), (1, 0));
        app.wb.undo();
        let c = app.wb.construction();
        assert_eq!(point(c, "Pointp"), (0.0, 0.0));
        assert!(c.id("Pointp_{1}").is_none());
    }

    #[test]
    fn polygon_area_keeps_its_region_anchor_after_ggb_reload() {
        let mut app = app("A=(1,1)\nB=(5,1)\nC=(1,4)\np=Polygon(A,B,C)", Tool::Area);
        click_tool(&mut app, 2.0, 1.51);
        let bytes = app.wb.export_ggb(None).unwrap();
        app.wb.load_bytes(&bytes, "area.ggb").unwrap();
        let (x, y) = point(app.wb.construction(), "Pointp");
        assert!(
            (x - 2.0).abs() < 1e-9 && (y - 1.51).abs() < 1e-9,
            "{x}, {y}"
        );
        app.wb.export_ggb(None).unwrap();
    }

    #[test]
    fn polygon_area_anchor_stays_on_the_side_after_reopening_a_collapsed_polygon() {
        // `area_polygon_reopen_while_collapsed`: a saved file keeps the
        // anchor's coordinates, not its place in the polygon, so a polygon
        // reopened while collapsed keeps the anchor on AB when it regains
        // its shape.
        let mut app = app("A=(1,1)\nB=(5,1)\nC=(1,4)\np=Polygon(A,B,C)", Tool::Area);
        click_tool(&mut app, 2.0, 1.51);
        app.wb.run_line("C = (1, 1)").unwrap();
        let collapsed = point(app.wb.construction(), "Pointp");
        assert!((collapsed.0 - 2.0).abs() < 1e-9 && collapsed.1 == 1.0);
        let bytes = app.wb.export_ggb(None).unwrap();
        app.wb.load_bytes(&bytes, "area.ggb").unwrap();
        let (x, y) = point(app.wb.construction(), "Pointp");
        assert!((x - collapsed.0).abs() < 1e-9 && y == collapsed.1);
        app.wb.run_line("C = (1, 4)").unwrap();
        let (x, y) = point(app.wb.construction(), "Pointp");
        assert!((x - 2.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9, "{x}, {y}");
    }

    #[test]
    fn polygon_area_anchor_is_bounded_after_its_polygon_grows() {
        let mut app = app(
            "n = 3\np = Polygon(Sequence((k, k^2), k, 1, n))",
            Tool::Area,
        );
        click_tool(&mut app, 2.0, 4.51);
        let c = app.wb.construction();
        assert!(c.value(c.id("Pointp").unwrap()).is_defined());
        app.wb.run_lines(&["n = 4097".into()]).unwrap();
        let c = app.wb.construction();
        assert!(!c.value(c.id("Pointp").unwrap()).is_defined());
        app.wb.run_lines(&["n = 3".into()]).unwrap();
        let (x, y) = point(app.wb.construction(), "Pointp");
        assert!(
            (x - 2.0).abs() < 1e-9 && (y - 4.51).abs() < 1e-9,
            "{x}, {y}"
        );
    }

    #[test]
    fn polygon_area_sets_saved_presentation_in_the_same_undo_step() {
        use crate::properties::Field;
        let mut app = app("A=(1,1)\nB=(5,1)\nC=(1,4)\np=Polygon(A,B,C)", Tool::Area);
        app.wb
            .edit_property(&["A".into()], Field::ShowLabel, "false", None)
            .unwrap();
        click_tool(&mut app, 2.0, 1.51);
        for reloaded in [false, true] {
            if reloaded {
                let bytes = app.wb.export_ggb(None).unwrap();
                app.wb.load_bytes(&bytes, "area.ggb").unwrap();
            }
            let c = app.wb.construction();
            assert!(c.drawing_style(c.id("A").unwrap()).show_label);
            assert!(app.wb.auxiliary_object(c.id("Pointp").unwrap()));
            assert!(!app.wb.is_visible(c.id("Pointp").unwrap()));
            assert_eq!(
                app.wb
                    .property_value(c.id("Textp").unwrap(), Field::TextBackground),
                "#FFFFFF"
            );
            if !reloaded {
                assert_eq!(app.wb.undo_depth(), (2, 0));
                assert!(app.undo());
                let c = app.wb.construction();
                assert!(!c.drawing_style(c.id("A").unwrap()).show_label);
                assert!(c.id("Textp").is_none());
                assert!(app.redo());
            }
        }
    }

    #[test]
    fn polygon_area_with_anonymous_vertices_uses_the_polygon_label() {
        for script in [
            "p = Polygon((1,1),(5,1),(1,4))",
            "A = (1,1)\np = Polygon(A,(5,1),(1,4))",
        ] {
            let mut app = app(script, Tool::Area);
            click_tool(&mut app, 2.0, 1.51);
            let c = app.wb.construction();
            let text = c.id("Textp").expect("area label for the polygon");
            let caption = c.text(text).unwrap();
            let (subject, value) = caption.rsplit_once(" = ").unwrap();
            assert_eq!(subject.split_whitespace().last(), Some("p"));
            assert_eq!(value, "6");
            let anchor = c.id("Pointp").expect("area anchor for the polygon");
            assert_eq!(
                c.text_position(text),
                Some(geo_kernel::kernel::text::TextPosition::Point(anchor))
            );
            assert_eq!(app.wb.undo_depth(), (1, 0));
        }
    }

    #[test]
    fn polygon_area_caps_label_search_and_shape_preparation() {
        let long_label = "p".repeat(crate::tools::MAX_PLACED_TEXT_CHARS + 1);
        assert!(polygon_area_labels(&long_label, |_| false).is_none());
        assert!(area_vertex_names([long_label.as_str()]).is_none());
        assert_eq!(area_vertex_names(["A", "B", "C"]).as_deref(), Some("ABC"));
        let first_free = format!("Textp_{{{AREA_LABEL_CANDIDATES}}}");
        assert!(
            polygon_area_labels("p", |name| name.starts_with("Text") && name != first_free)
                .is_none()
        );
        assert_eq!(
            polygon_area_labels("p", |name| name == "Pointp"),
            Some((
                "Textp".to_owned(),
                "Pointp".to_owned(),
                vec![("Pointp".to_owned(), "Pointp_{1}".to_owned())]
            ))
        );

        let app = app("p = Polygon(Sequence((k, k^2), k, 1, 4097))", Tool::Area);
        let c = app.wb.construction();
        assert_eq!(
            polygon_area(c, c.id("p").unwrap(), (1.0, 1.0), false),
            Outcome::Ignored
        );
    }

    #[test]
    fn roots_caps_the_search_for_free_output_labels() {
        let mut source = String::from("f(x) = x^2 - 1\n");
        for label in crate::labels::free_point_labels(|_| false).take(2100) {
            use std::fmt::Write;
            writeln!(source, "{label} = (100, 100)").unwrap();
        }
        let mut app = app(&source, Tool::Roots);
        let count = app.wb.construction().len();
        assert_eq!(count, 2101);
        click_tool(&mut app, 0.0, -1.0);
        assert_eq!(app.wb.construction().len(), count);
        assert_eq!(app.wb.undo_depth(), (0, 0));
    }

    #[test]
    fn fixed_tool_numeric_input_is_bounded() {
        let mut app = app("a = 2", Tool::SegmentFixed);
        app.number_text = "a + 1".to_owned();
        assert_eq!(app.tool_number_value(), Some(3.0));
        app.number_text = format!("{}1", " ".repeat(4096));
        assert_eq!(app.tool_number_value(), None);
    }

    #[test]
    fn fixed_segment_creates_a_movable_endpoint_after_placing_its_start() {
        let mut app = app("", Tool::SegmentFixed);
        click_tool(&mut app, 1.0, 1.0);
        assert!(app.tool.asking().is_some());
        answer_tool(&mut app, 4.0);
        let c = app.wb.construction();
        let b = c.id("B").unwrap();
        assert_eq!(point(c, "B"), (5.0, 1.0));
        assert!(interact::movable(c, b));
        assert_eq!(c.kind(c.id("f").unwrap()), Kind::Segment);
        assert_eq!(app.wb.undo_depth(), (2, 0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["A"]);
        assert!(app.undo());
        assert!(labels(&app).is_empty());
    }

    #[test]
    fn fixed_angle_accepts_a_segment_and_creates_a_rotated_point() {
        let mut app = app(
            "A = (2, 0)\nB = (0, 0)\nf = Segment(A, B)",
            Tool::AngleFixed,
        );
        click_tool(&mut app, 1.0, 0.0);
        assert!(app.tool.asking().is_some());
        answer_tool(&mut app, 90.0);
        let c = app.wb.construction();
        let p = point(c, "B'");
        assert!(
            (p.0 - 2.0).abs() < 1e-9 && (p.1 + 2.0).abs() < 1e-9,
            "{p:?}"
        );
        assert!(c.ids().any(|id| c.kind(id) == Kind::Angle));
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["A", "B", "f"]);
    }

    /// `doAngleFixed` takes any segment, a side a polygon command made
    /// too: its end turns about its start (`createAngle(getEndPoint(),
    /// getStartPoint())`).
    #[test]
    fn fixed_angle_accepts_a_computed_segment() {
        // the side of a regular polygon runs between its vertex objects
        let mut first = app(
            "A = (0, 0)\nB = (2, 0)\np = Polygon(A, B, 4)",
            Tool::AngleFixed,
        );
        let app_of = |src| self::app(src, Tool::AngleFixed);
        let mut app = std::mem::replace(&mut first, app_of("A = (0, 0)"));
        click_tool(&mut app, 2.0, 1.0);
        assert!(app.tool.asking().is_some());
        answer_tool(&mut app, 90.0);
        let c = app.wb.construction();
        // the side from B to C: C turns about B
        let p = point(c, "C'");
        assert!(p.0.abs() < 1e-9 && p.1.abs() < 1e-9, "{p:?}");
        assert_eq!(app.wb.undo_depth(), (1, 0));

        // a translated segment has no point objects at its ends
        let mut app = app_of(
            "A = (0, 0)\nB = (2, 0)\nf = Segment(A, B)\nu = Vector((0, 1))\ng = Translate(f, u)",
        );
        click_tool(&mut app, 1.0, 1.0);
        assert!(app.tool.asking().is_some());
        answer_tool(&mut app, 90.0);
        let c = app.wb.construction();
        let created: Vec<_> = c.ids().filter(|&id| c.kind(id) == Kind::Point).collect();
        let rotated = *created.last().unwrap();
        let Value::Point { x, y } = c.value(rotated) else {
            panic!("no point")
        };
        assert!((x - 0.0).abs() < 1e-9 && (y - 3.0).abs() < 1e-9, "{x} {y}");
        assert!(c.ids().any(|id| c.kind(id) == Kind::Angle));
        // the angle follows the segment
        let mut app2 = app;
        assert!(app2
            .wb
            .move_point(app2.wb.construction().id("B").unwrap(), 2.0, 1.0));
        let c = app2.wb.construction();
        let Value::Point { x, y } = c.value(rotated) else {
            panic!("no point")
        };
        assert!((x + 1.0).abs() < 1e-9 && (y - 3.0).abs() < 1e-9, "{x} {y}");
        assert!(app2.undo());
        assert!(app2.undo());
        assert!(!app2
            .wb
            .construction()
            .ids()
            .any(|id| app2.wb.construction().kind(id) == Kind::Angle));
    }

    #[test]
    fn rigid_polygon_closes_at_the_first_vertex() {
        let mut app = app("", Tool::RigidPolygon);
        for (x, y) in [(1.0, 1.0), (4.0, 1.0), (1.0, 4.0)] {
            click_tool(&mut app, x, y);
        }
        assert_eq!(picks(&app), ["A", "B", "C"]);
        click_tool(&mut app, 1.0, 1.0);
        let c = app.wb.construction();
        assert!(c.ids().any(|id| c.kind(id) == Kind::Polygon));
        assert!(!interact::movable(c, c.id("C").unwrap()));
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert!(labels(&app).is_empty());
    }

    #[test]
    fn rigid_polygon_caps_pending_vertices() {
        let mut tool = crate::tools::ToolState::new(Tool::RigidPolygon);
        for i in 0..1001 {
            tool.click(
                Some((&format!("P_{{{i}}}"), Kind::Point)),
                (0.0, 0.0),
                &|_| true,
            );
        }
        assert_eq!(tool.picks().len(), 1000);
        assert!(matches!(
            tool.click(Some(("P_{0}", Kind::Point)), (0.0, 0.0), &|_| false),
            Outcome::Run(_)
        ));
    }

    #[test]
    fn oversized_shapes_do_not_place_free_points_or_start_a_copy() {
        for (tool, command) in [
            (Tool::RigidPolygon, "Polygon"),
            (Tool::PointOnObject, "Polygon"),
            (Tool::PointOnObject, "PolyLine"),
            (Tool::Relation, "Polygon"),
        ] {
            let source = format!("L = Sequence((k, k^2), k, 1, 4097)\np = {command}(L)");
            let mut app = app(&source, tool);
            click_tool(&mut app, 1.0, 1.0);
            assert_eq!(labels(&app), ["L", "p"], "{tool:?}");
            // Relation may pick the separately visible source list.
            if tool != Tool::Relation {
                assert!(picks(&app).is_empty(), "{tool:?}");
            } else {
                assert!(!picks(&app).iter().any(|label| label == "p"), "{tool:?}");
            }
            assert_eq!(app.wb.undo_depth(), (0, 0));
        }
    }

    #[test]
    fn rigid_polygon_copy_checks_the_full_shape_budget() {
        for (count, expected) in [(1000, Some(1000)), (1001, None), (4097, None)] {
            let source = format!("L = Sequence((k, k^2), k, 1, {count})\np = Polygon(L)");
            let app = app(&source, Tool::RigidPolygon);
            let c = app.wb.construction();
            let id = c.id("p").unwrap();
            assert_eq!(rigid_copy_size(c, id), expected);
        }
    }

    #[test]
    fn point_on_object_joins_the_polygon_boundary_instead_of_a_side() {
        let mut app = app(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\np = Polygon(A, B, C)",
            Tool::PointOnObject,
        );
        click_tool(&mut app, 2.0, 0.0);
        let c = app.wb.construction();
        assert_eq!(
            c.def(c.id("D").unwrap()),
            Def::Path(PathDef::On {
                path: c.id("p").unwrap()
            })
        );
    }

    #[test]
    fn a_point_on_an_object_moves_along_a_function() {
        let mut app = app("f(x) = x^2", Tool::PointOnObject);
        click_tool(&mut app, 1.0, 1.0);
        let c = app.wb.construction();
        let p = c.id("A").unwrap();
        assert_eq!(
            c.def(p),
            Def::Path(PathDef::On {
                path: c.id("f").unwrap()
            })
        );
        assert!(app.wb.move_point(p, 2.0, 4.0));
        assert_eq!(point(app.wb.construction(), "A"), (2.0, 4.0));
    }

    #[test]
    fn relation_reports_two_objects_without_creating_one() {
        let mut app = app("A = (1, 1)\nB = (2, 1)", Tool::Relation);
        click_tool(&mut app, 1.0, 1.0);
        click_tool(&mut app, 4.0, 4.0);
        assert_eq!(picks(&app), ["A"]);
        click_tool(&mut app, 2.0, 1.0);
        assert!(!app.relation_report.as_ref().unwrap().is_empty());
        assert_eq!(labels(&app), ["A", "B"]);
        assert_eq!(app.wb.undo_depth(), (0, 0));
    }

    /// The slider dialog makes an integer slider `n` (`rbInteger`) with the
    /// width and the fixed flag it was given, as one undo step.
    #[test]
    fn slider_dialog_takes_integer_width_and_fixed() {
        let mut app = app("n = 3", Tool::Slider);
        app.tool.begin_control((100.0, 100.0));
        let (min, max, step) = crate::tools::SliderOptions::INTEGER;
        let options = crate::tools::SliderOptions {
            min,
            max,
            step,
            width: 150.0,
            fixed: true,
            integer: true,
            angle: false,
        };
        let outcome = {
            let c = app.wb.construction();
            app.tool.finish_slider_with(options, |l| c.id(l).is_some())
        };
        app.apply_outcome(outcome);
        let c = app.wb.construction();
        let i = c.id("i").expect("`n` is taken, so `i`");
        assert_eq!(c.slider_interval(i), Some((1.0, 30.0)));
        let style = c.slider_style(i);
        assert_eq!(
            (style.width, style.fixed, style.step),
            (150.0, true, Some(1.0))
        );
        assert_eq!(c.value(i), Value::Number(1.0));
        assert_eq!(app.wb.undo_depth(), (1, 0));
    }

    /// A drag of the circle with radius tool from a point makes the circle
    /// through the release point as one undo step; a click on the point
    /// asks for the radius (`wrapMouseReleased`, `MODE_CIRCLE_POINT_RADIUS`).
    #[test]
    fn circle_radius_takes_the_radius_from_a_drag() {
        let mut app = app("A = (1, 1)", Tool::CircleRadius);
        let reach = reach(&app);
        app.tool_press = Some(app.press_tool(&t(), at(1.0, 1.0), &reach));
        assert!(
            app.tool.asking().is_none(),
            "the press only marks the centre"
        );
        assert_eq!(
            app.radius_drag_preview(at(4.0, 5.0), &reach),
            Some((1.0, 1.0))
        );
        let press = app.tool_press.take().unwrap();
        app.release_tool(press, &t(), at(4.0, 5.0), &reach);
        assert_eq!(app.wb.definition("c"), Some("Circle(A, 5)"));
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.tool.picks().is_empty());
        click_tool(&mut app, 1.0, 1.0);
        assert!(app.tool.asking().is_some(), "a click asks for the radius");
    }

    /// A selection rectangle of the relation tool reports on the points it
    /// encloses, up to four (`processSelectionRectangle`, `MODE_RELATION`).
    #[test]
    fn relation_rectangle_reports_the_enclosed_points() {
        let src = "A = (1, 1)\nB = (2, 1)\nC = (3, 1)\nD = (5, 5)";
        let mut app = app(src, Tool::Relation);
        app.relation_rectangle(&t(), &selection((0.5, 0.5), (3.5, 1.5)));
        let c = app.wb.construction();
        let ids: Vec<_> = ["A", "B", "C"].iter().map(|l| c.id(l).unwrap()).collect();
        let report = app.relation_report.clone().expect("a report");
        assert!(!report.is_empty());
        assert_eq!(Some(report), c.compare_many(&ids));
        assert_eq!(app.wb.undo_depth(), (0, 0));
        let mut app = self::app(src, Tool::Relation);
        app.relation_rectangle(&t(), &selection((4.5, 4.5), (5.5, 5.5)));
        assert!(
            app.relation_report.is_none(),
            "one point compares with nothing"
        );
    }

    #[test]
    fn the_relation_rectangle_skips_the_object_after_a_removed_one() {
        // enclosed in drawing order: the segments s and u, then A, B, C and
        // D. Removing s skips u, which stays; its end points A and B go as
        // its parents, and the top hits are the points C and D.
        let src = "A = (1, 1)\nB = (2, 1)\nC = (3, 1)\nD = (3.2, 1.2)\n\
                   s = Segment(A, B)\nu = Segment(A, B)";
        let mut app = app(src, Tool::Relation);
        let c = app.wb.construction();
        let order = |label| c.drawing_order(c.id(label).unwrap());
        assert!(order("s") < order("u") && order("u") < order("A"));
        app.relation_rectangle(&t(), &selection((0.5, 0.5), (3.5, 1.5)));
        let c = app.wb.construction();
        let ids: Vec<_> = ["C", "D"].iter().map(|l| c.id(l).unwrap()).collect();
        let report = app.relation_report.clone().expect("a report");
        assert_eq!(Some(report), c.compare_many(&ids));
    }

    fn definitions(app: &App) -> Vec<String> {
        let c = app.wb.construction();
        c.ids()
            .filter_map(|id| app.wb.definition(c.label(id)).map(str::to_owned))
            .collect()
    }

    /// A transformation's selection rectangle takes what lies inside but
    /// the vertices and sides of a polygon inside (`removeParentPoints`);
    /// the next pick transforms each of them, as one undo step.
    #[test]
    fn reflect_rectangle_transforms_each_selected_object() {
        let src =
            "A = (1, 1)\nB = (2, 1)\nC = (2, 2)\np = Polygon(A, B, C)\nD = (1.5, 3)\nM = (5, 5)";
        let mut app = app(src, Tool::ReflectPoint);
        app.transform_rectangle(&t(), &selection((0.5, 0.5), (2.5, 3.5)));
        let mut selected = app.selected_labels();
        selected.sort();
        assert_eq!(selected, ["D", "p"]);
        assert_eq!(app.wb.undo_depth(), (0, 0));
        click_tool(&mut app, 5.0, 5.0);
        let defs = definitions(&app);
        for want in ["Reflect(p, M)", "Reflect(D, M)"] {
            assert!(defs.iter().any(|d| d == want), "{want} in {defs:?}");
        }
        assert!(!defs.iter().any(|d| d == "Reflect(A, M)"), "{defs:?}");
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(labels(&app).len(), src.lines().count() + 3);
    }

    /// The vector of two points is made once and translates every object
    /// the rectangle chose (`translateByVector`).
    #[test]
    fn translate_rectangle_shares_the_vector_of_two_points() {
        let src = "D = (1, 1)\nE = (2, 1)\nF = (5, 5)\nG = (6, 5)";
        let mut app = app(src, Tool::Translate);
        app.transform_rectangle(&t(), &selection((0.5, 0.5), (2.5, 1.5)));
        click_tool(&mut app, 5.0, 5.0);
        click_tool(&mut app, 6.0, 5.0);
        let defs = definitions(&app);
        for want in ["Vector(F, G)", "Translate(D, u)", "Translate(E, u)"] {
            assert!(defs.iter().any(|d| d == want), "{want} in {defs:?}");
        }
        assert_eq!(defs.iter().filter(|d| d.starts_with("Vector(")).count(), 1);
    }

    /// Copy Visual Style chosen while the move rectangle is shown selects
    /// what it encloses; the first click gives its style to those of them
    /// that pass `getSpecificTest` of the source (`copyVisualStyle`).
    #[test]
    fn copy_style_gives_the_enclosed_objects_of_the_class_the_style_of_the_first_click() {
        use crate::properties::Field;
        let src = "D = (1, 1)\nE = (2, 1)\nf = Segment(D, E)\nM = (5, 5)";
        let mut app = app(src, Tool::Move);
        app.wb
            .edit_property(&["M".into()], Field::PointSize, "8", None)
            .unwrap();
        app.move_rectangle(&t(), &selection((0.5, 0.5), (2.5, 1.5)));
        app.select_tool(Tool::CopyVisualStyle);
        let mut selected = app.selected_labels();
        selected.sort();
        assert_eq!(selected, ["D", "E", "f"]);
        let m = app.wb.construction().id("M");
        assert!(app.editor_click(m, &t(), at(5.0, 5.0)));
        let value = |app: &App, label, field| {
            let c = app.wb.construction();
            app.wb.property_value(c.id(label).unwrap(), field)
        };
        assert_eq!(value(&app, "D", Field::PointSize), "8");
        assert_eq!(value(&app, "E", Field::PointSize), "8");
        assert_ne!(
            value(&app, "f", Field::Color),
            value(&app, "M", Field::Color)
        );
        assert!(app.selected_labels().is_empty());
        // the source stays until it is clicked again; the step is stored then
        app.select_tool(Tool::Move);
        assert!(app.undo());
        assert_eq!(value(&app, "D", Field::PointSize), "5");
    }

    /// A tool chosen while the move tool's rectangle is still shown takes
    /// what it encloses (`setMode`, `usesSelectionRectangleAsInput`;
    /// `FitLineToolTest.fitLineForPointsSelectedBeforeModeChange`); the
    /// inversion does not, and a press ends the kept rectangle.
    #[test]
    fn a_tool_chosen_after_the_move_rectangle_takes_what_it_encloses() {
        let src = "D = (1, 1)\nE = (2, 1)\nM = (5, 5)";
        let mut app = app(src, Tool::Move);
        app.move_rectangle(&t(), &selection((0.5, 0.5), (2.5, 1.5)));
        assert!(app.kept_rectangle.is_some());
        app.select_tool(Tool::ReflectPoint);
        assert!(app.kept_rectangle.is_none());
        let mut selected = app.selected_labels();
        selected.sort();
        assert_eq!(selected, ["D", "E"]);
        click_tool(&mut app, 5.0, 5.0);
        let defs = definitions(&app);
        for want in ["Reflect(D, M)", "Reflect(E, M)"] {
            assert!(defs.iter().any(|d| d == want), "{want} in {defs:?}");
        }

        let mut app = self::app(TWO_POINTS, Tool::Move);
        app.move_rectangle(&t(), &selection((0.5, -0.5), (2.5, -3.5)));
        app.select_tool(Tool::FitLine);
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B})"));

        let mut app = self::app(src, Tool::Move);
        app.move_rectangle(&t(), &selection((0.5, 0.5), (2.5, 1.5)));
        app.select_tool(Tool::ReflectCircle);
        assert!(app.tool.picks().is_empty());

        // a rectangle that encloses nothing stays drawn and gives nothing
        let mut app = self::app(src, Tool::Move);
        app.move_rectangle(&t(), &selection((8.0, 8.0), (9.0, 9.0)));
        assert!(app.kept_rectangle.is_some());
        app.select_tool(Tool::FitLine);
        assert!(app.tool.picks().is_empty() && app.wb.definition("f").is_none());
        let mut app = self::app(src, Tool::Move);
        app.move_rectangle(&t(), &selection((8.0, 8.0), (9.0, 9.0)));
        app.select_tool(Tool::ReflectPoint);
        assert!(app.tool.picks().is_empty() && app.selected_labels().is_empty());

        // Escape, undo, a deletion and a loaded document end it
        let ends: [fn(&mut App); 4] = [
            |app| app.reset_tool(),
            |app| {
                app.undo();
            },
            |app| {
                let id = app.wb.construction().id("M").unwrap();
                app.delete_object(id);
            },
            |app| app.document_loaded(None),
        ];
        for end in ends {
            let mut app = self::app(src, Tool::Move);
            app.wb.run_line("N = (7, 7)").unwrap();
            app.move_rectangle(&t(), &selection((0.5, 0.5), (2.5, 1.5)));
            end(&mut app);
            app.select_tool(Tool::ReflectPoint);
            click_tool(&mut app, 7.0, 7.0);
            let defs = definitions(&app);
            assert!(!defs.iter().any(|d| d.starts_with("Reflect(")), "{defs:?}");
        }
    }

    #[test]
    fn extremum_takes_a_function_and_undoes_its_points() {
        let mut app = app("f(x) = (x - 1)^2 + 1", Tool::Extremum);
        click_tool(&mut app, 4.0, 4.0);
        assert_eq!(labels(&app), ["f"]);
        click_tool(&mut app, 1.0, 1.0);
        let c = app.wb.construction();
        assert_eq!(point(c, "A"), (1.0, 1.0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["f"]);
        assert!(!app.undo());
    }

    #[test]
    fn roots_uses_the_line_of_a_segment_or_ray_beyond_its_ends() {
        for command in ["Segment", "Ray"] {
            let mut app = app(
                &format!("P = (2, 1)\nQ = (3, 2)\ns = {command}(P, Q)"),
                Tool::Roots,
            );
            click_tool(&mut app, 2.5, 1.5);
            assert_eq!(point(app.wb.construction(), "A"), (1.0, 0.0));
            let bytes = app.wb.export_ggb(None).unwrap();
            let mut opened = Workbench::default();
            opened.load_bytes(&bytes, "root.ggb").unwrap();
            assert_eq!(point(opened.construction(), "A"), (1.0, 0.0));
            let q = opened.construction().id("Q").unwrap();
            opened.move_point(q, 2.0, 2.0);
            assert_eq!(point(opened.construction(), "A"), (2.0, 0.0));
            opened.move_point(q, 3.0, 1.0);
            let c = opened.construction();
            assert_eq!(c.point(c.id("A").unwrap()), None);
            assert!(app.undo());
            assert!(app.wb.construction().id("A").is_none());
        }
    }

    #[test]
    fn roots_takes_a_function_and_undoes_all_outputs_together() {
        let mut app = app("f(x) = x^2 - 1", Tool::Roots);
        click_tool(&mut app, 4.0, 4.0);
        assert_eq!(labels(&app), ["f"]);
        click_tool(&mut app, 0.0, -1.0);
        let c = app.wb.construction();
        assert_eq!(point(c, "A"), (-1.0, 0.0));
        assert_eq!(point(c, "B"), (1.0, 0.0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["f"]);
        assert!(!app.undo());
    }

    #[test]
    fn point_on_object_places_a_point_inside_a_polygon() {
        let mut app = app(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\np = Polygon(A, B, C)",
            Tool::PointOnObject,
        );
        click_tool(&mut app, 0.0, 0.0);
        assert!(app.wb.construction().id("D").is_none());
        click_tool(&mut app, 1.0, 1.0);
        let c = app.wb.construction();
        let d = c.id("D").unwrap();
        assert_eq!(
            c.def(d),
            Def::Path(PathDef::InRegion {
                region: c.id("p").unwrap()
            })
        );
        assert_eq!(point(c, "D"), (1.0, 1.0));
        assert!(app.undo());
        assert!(app.wb.construction().id("D").is_none());
    }

    #[test]
    fn point_on_object_takes_a_curve_and_the_inside_of_a_filled_conic() {
        let mut app = app(
            "a = Curve(t, t^2 / 4, t, -5, 5)\nc = Circle((6, 0), 2)",
            Tool::PointOnObject,
        );
        app.wb
            .edit_property(&["c".into()], Field::FillOpacity, "25", None)
            .unwrap();
        click_tool(&mut app, 2.0, 1.0);
        let c = app.wb.construction();
        let a = c.id("A").unwrap();
        assert_eq!(
            c.def(a),
            Def::Path(PathDef::On {
                path: c.id("a").unwrap()
            })
        );
        let (x, y) = point(c, "A");
        assert!((y - x * x / 4.0).abs() < 1e-9, "{x} {y}");
        click_tool(&mut app, 6.5, 0.5);
        let c = app.wb.construction();
        let b = c.id("B").unwrap();
        assert_eq!(
            c.def(b),
            Def::Path(PathDef::InRegion {
                region: c.id("c").unwrap()
            })
        );
        assert_eq!(point(c, "B"), (6.5, 0.5));
        // the inside of an unfilled conic takes no point
        let mut app = self::app("c = Circle((6, 0), 2)", Tool::PointOnObject);
        click_tool(&mut app, 6.5, 0.5);
        let c = app.wb.construction();
        assert!(c.def(c.id("A").unwrap()).is_free());
    }

    #[test]
    fn attach_detach_redefines_the_same_point_and_keeps_its_dependents() {
        let mut app = app(
            "A = (0, 0)\nB = (4, 0)\nf = Segment(A, B)\nP = (2, 2)\nM = Midpoint(A, P)",
            Tool::AttachDetach,
        );
        click_tool(&mut app, 2.0, 2.0);
        assert_eq!(picks(&app), ["P"]);
        click_tool(&mut app, 3.0, 0.0);
        let c = app.wb.construction();
        let p = c.id("P").unwrap();
        assert_eq!(
            c.def(p),
            Def::Path(PathDef::On {
                path: c.id("f").unwrap()
            })
        );
        assert_eq!(point(c, "P"), (3.0, 0.0));
        assert_eq!(point(c, "M"), (1.5, 0.0));
        click_tool(&mut app, 3.0, 0.0);
        assert!(matches!(app.wb.construction().def(p), Def::Path(_)));
        click_tool(&mut app, 3.02, 0.0);
        assert!(app.wb.construction().def(p).is_free());
        assert_eq!(app.wb.undo_depth(), (2, 0));
        assert!(app.undo());
        assert!(matches!(app.wb.construction().def(p), Def::Path(_)));
        assert!(app.undo());
        assert_eq!(point(app.wb.construction(), "P"), (2.0, 2.0));
    }

    #[test]
    fn attach_detach_merges_a_point_released_on_another_point() {
        // `attachDetach`: a point with dependents that leaves its path and
        // is released on another point is replaced by it
        // (`Construction.replace`); `B` and what it reads move before the
        // place of `P`.
        let mut app = app(
            "A = (0, 0)\nE = (4, 0)\nf = Segment(A, E)\nP = Point(f)\nM = Midpoint(A, P)\nQ = (2, 2)\nB = Q + (1, 1)",
            Tool::AttachDetach,
        );
        let c = app.wb.construction();
        assert!(app.wb.move_point(c.id("P").unwrap(), 2.0, 0.0));
        let depth = app.wb.undo_depth();
        let r = reach(&app);
        let press = app.press_tool(&t(), at(2.0, 0.0), &r);
        app.release_tool(press, &t(), at(3.0, 3.0), &r);
        let c = app.wb.construction();
        assert!(c.id("P").is_none());
        let m = c.id("M").unwrap();
        assert_eq!(point(c, "M"), (1.5, 1.5));
        assert!(c.inputs(m).any(|id| c.label(id) == "B"));
        assert_eq!(app.wb.undo_depth().0, depth.0 + 1);
        assert!(app.undo());
        let c = app.wb.construction();
        assert!(c.id("P").is_some());
        assert_eq!(point(c, "M"), (1.0, 0.0));
        // a point without dependents is not merged
        let mut app = self::app(
            "A = (0, 0)\nE = (4, 0)\nf = Segment(A, E)\nP = Point(f)\nB = (3, 3)",
            Tool::AttachDetach,
        );
        let c = app.wb.construction();
        assert!(app.wb.move_point(c.id("P").unwrap(), 2.0, 0.0));
        let press = app.press_tool(&t(), at(2.0, 0.0), &r);
        app.release_tool(press, &t(), at(3.0, 3.0), &r);
        assert!(app.wb.construction().id("P").is_some());
    }

    #[test]
    fn attach_detach_takes_the_region_with_alt() {
        for (alt, expected) in [(false, "Point"), (true, "PointIn")] {
            let mut app = app("c = Circle((0, 0), 2)\nP = (5, 5)", Tool::AttachDetach);
            app.wb.run_input_line("SetFilling(c, 0.25)").unwrap();
            app.press_alt = alt;
            click_tool(&mut app, 5.0, 5.0);
            click_tool(&mut app, 2.0, 0.0);
            let c = app.wb.construction();
            let p = c.id("P").unwrap();
            let region = matches!(c.def(p), Def::Path(PathDef::InRegion { .. }));
            assert_eq!(region, expected == "PointIn", "alt {alt}");
            // one step after the filling
            assert_eq!(app.wb.undo_depth(), (2, 0));
            assert!(app.undo());
            let c = app.wb.construction();
            assert!(c.def(c.id("P").unwrap()).is_free());
        }
    }

    fn picks(app: &App) -> Vec<String> {
        app.tool
            .picks()
            .iter()
            .map(|p| p.label().to_owned())
            .collect()
    }

    fn type_line(app: &mut App, line: &str) {
        app.input = line.to_owned();
        app.submit_input();
    }

    /// The segment tool holding its first point A (pending), with one step
    /// to redo (a typed `Y`, undone).
    fn segment_use_with_a_redo() -> App {
        let mut app = app("Z = (9, 9)\n", Tool::Segment);
        let r = reach(&app);
        type_line(&mut app, "Y = (8, 8)");
        assert!(app.undo());
        assert_eq!(app.wb.undo_depth(), (0, 1));
        app.press_tool(&t(), at(1.0, 1.0), &r);
        assert_eq!(picks(&app), ["A"]);
        assert_eq!(labels(&app), ["Z", "A"]);
        app
    }

    /// Undo in the middle of a use takes only the use back and leaves the
    /// redo stack as it was (`Kernel.undo`, `restoreStateForModeStarting`).
    #[test]
    fn undo_mid_use_takes_only_the_use_back() {
        let mut app = segment_use_with_a_redo();
        assert!(app.can_undo());
        assert!(app.undo());
        assert!(picks(&app).is_empty());
        assert_eq!(labels(&app), ["Z"]);
        assert_eq!(app.wb.undo_depth(), (0, 1));
        assert!(!app.can_undo());
        assert!(app.redo());
        assert_eq!(labels(&app), ["Z", "Y"]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
    }

    /// Redo in the middle of a use ends it unfinished, then redoes.
    #[test]
    fn redo_mid_use_takes_the_use_back_then_redoes() {
        let mut app = segment_use_with_a_redo();
        assert!(app.redo());
        assert!(picks(&app).is_empty());
        assert_eq!(labels(&app), ["Z", "Y"]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["Z"]);
        assert!(!app.can_undo());
    }

    /// A line typed in the middle of a use: one that fails changes nothing
    /// and the use goes on; one that runs takes the use back (its point does
    /// not survive as an orphan) and is the only step.
    #[test]
    fn a_line_typed_mid_use_keeps_the_use_only_when_it_fails() {
        let mut app = app("Z = (9, 9)\n", Tool::Segment);
        let r = reach(&app);
        app.press_tool(&t(), at(1.0, 1.0), &r);
        type_line(&mut app, "Nonsense((");
        assert!(app.input_error.is_some());
        assert_eq!(picks(&app), ["A"]);
        assert_eq!(labels(&app), ["Z", "A"]);
        assert_eq!(app.wb.undo_depth(), (0, 0));
        // The use can still finish, as one step.
        let press = app.press_tool(&t(), at(2.0, 2.0), &r);
        app.release_tool(press, &t(), at(2.0, 2.0), &r);
        assert!(picks(&app).is_empty());
        assert_eq!(labels(&app), ["Z", "A", "B", "f"]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["Z"]);

        app.press_tool(&t(), at(1.0, 1.0), &r);
        type_line(&mut app, "Y = (8, 8)");
        assert!(picks(&app).is_empty());
        assert_eq!(labels(&app), ["Z", "Y"]);
        app.select_tool(Tool::Move);
        assert_eq!(labels(&app), ["Z", "Y"]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["Z"]);
    }

    /// A tool switch in the middle of the eraser's stroke stops it, and
    /// what it deleted is stored as one step (`storeUndoAfterDrag` runs at
    /// the release whatever the mode). Escape reaches the same end through
    /// the gesture's stop; this is any other switch.
    #[test]
    fn a_tool_switch_mid_stroke_ends_the_eraser() {
        let mut app = app(CIRCLE_AND_LINE, Tool::Delete);
        app.erasing = true;
        app.wb.begin_gesture();
        assert!(app.erase_at(&t(), at(0.0, 1.0), 4.0));
        assert_eq!(labels(&app), ["O", "P", "c", "Q", "R"]);
        app.select_tool(Tool::Move);
        assert!(!app.erasing);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(labels(&app), ["O", "P", "c", "Q", "R", "f"]);
    }

    /// One straight line of the pen at `y = 2`.
    const PEN_LINE: &str = "stroke1 = PenStroke((-3, 2), (-1, 2))\n";

    /// One drag of the eraser through the given places of the drawing, from
    /// the press to the release: whether each move took something.
    fn rub(app: &mut App, moves: &[(f64, f64)]) -> Vec<bool> {
        app.erasing = true;
        app.wb.begin_rub();
        let took = moves
            .iter()
            .map(|&(x, y)| app.erase_at(&t(), at(x, y), 5.0))
            .collect();
        app.erasing = false;
        app.wb.end_drag(None, true);
        took
    }

    /// The lines that are left of the pen stroke `stroke1` at `y = 2`, each
    /// from the first to the second `x`.
    fn assert_lines(app: &App, ends: &[(f64, f64)]) {
        let c = app.wb.construction();
        let stroke = c.stroke(c.id("stroke1").expect("the stroke"));
        let runs = stroke.expect("a pen stroke").runs(1);
        assert_eq!(runs.len(), ends.len(), "{runs:?}");
        for (run, &(from, to)) in runs.iter().zip(ends) {
            let (first, last) = (run[0], run[run.len() - 1]);
            let near = |(x, y): (f64, f64), wanted: f64| {
                (x - wanted).abs() < 1e-9 && (y - 2.0).abs() < 1e-9
            };
            assert!(near(first, from) && near(last, to), "{runs:?}");
        }
    }

    /// Row 393: the eraser takes only the part of a pen stroke under its
    /// square (`ModeDeleteLocus.deletePartOfPenStroke`). The recorded drag
    /// of the reference leaves two lines that end at -2.2 and at
    /// -1.7999999999999998. Undo and redo put the stroke itself back and
    /// forth, as for a stroke of the pen.
    #[test]
    fn the_eraser_takes_the_part_of_a_stroke_under_its_square() {
        let mut app = app(PEN_LINE, Tool::Delete);
        assert_eq!(rub(&mut app, &[(-2.0, 2.0)]), [true]);
        assert_eq!(labels(&app), ["stroke1"]);
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.wb.undo());
        assert_eq!(labels(&app), ["stroke1"]);
        assert_lines(&app, &[(-3.0, -1.0)]);
        assert!(app.wb.redo());
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
    }

    /// All moves of one drag are one step (`storeUndoAfterDrag`), also where
    /// every move takes another part of the same stroke.
    #[test]
    fn one_drag_of_the_eraser_over_a_stroke_is_one_step() {
        let mut app = app(PEN_LINE, Tool::Delete);
        let moves = [(-2.6, 2.0), (-2.0, 2.0), (-1.4, 2.0)];
        assert_eq!(rub(&mut app, &moves), [true, true, true]);
        let left = [(-3.0, -2.8), (-2.4, -2.2), (-1.8, -1.6), (-1.2, -1.0)];
        assert_lines(&app, &left);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.wb.undo());
        assert_lines(&app, &[(-3.0, -1.0)]);
        assert_eq!(app.wb.undo_depth(), (0, 1));
        assert!(app.wb.redo());
        assert_lines(&app, &left);
    }

    /// A stroke that is wholly under the square has nothing visible left and
    /// is deleted (`deletePart` returns false), and undo draws it again.
    #[test]
    fn a_stroke_wholly_under_the_square_is_deleted() {
        let mut app = app(
            "stroke1 = PenStroke((-2.05, 2), (-1.95, 2))\n",
            Tool::Delete,
        );
        assert_eq!(rub(&mut app, &[(-2.0, 2.0)]), [true]);
        assert!(labels(&app).is_empty());
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.wb.undo());
        assert_eq!(labels(&app), ["stroke1"]);
        assert_lines(&app, &[(-2.05, -1.95)]);
    }

    /// A drag that meets a pen stroke first takes strokes only
    /// (`penDeleteMode`), until the button goes up (`mousePressed`); a drag
    /// that meets another object first takes both (`objDeleteMode`).
    #[test]
    fn what_the_eraser_meets_first_says_what_its_drag_takes() {
        let src = "stroke1 = PenStroke((-3, 2), (-1, 2))\nC = (0, 2)\nD = (-2, 2.1)\n";
        let mut app = app(src, Tool::Delete);
        // D is under the first square with the stroke, C alone under the next
        assert_eq!(rub(&mut app, &[(-2.0, 2.0), (0.0, 2.0)]), [true, false]);
        assert_eq!(labels(&app), ["stroke1", "C", "D"]);
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        // the next press meets the point first
        assert_eq!(rub(&mut app, &[(0.0, 2.0), (-2.6, 2.0)]), [true, true]);
        assert_eq!(labels(&app), ["stroke1", "D"]);
        let left = [(-3.0, -2.8), (-2.4, -2.2), (-1.8, -1.0)];
        assert_lines(&app, &left);
        assert_eq!(app.wb.undo_depth(), (2, 0));
        // its step holds the document, for it deleted an object: undo loads
        // the last whole one and draws the stroke as the drag found it
        assert!(app.wb.undo());
        assert_eq!(labels(&app), ["stroke1", "C", "D"]);
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
        assert!(app.wb.undo());
        assert_lines(&app, &[(-3.0, -1.0)]);
        assert!(app.wb.redo());
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
        assert!(app.wb.redo());
        assert_eq!(labels(&app), ["stroke1", "D"]);
        assert_lines(&app, &left);
    }

    /// The pen's eraser takes pen strokes only, also when its drag meets
    /// another object first: `EuclidianPen.handleMouseDraggedForPenMode`
    /// calls `handleMouseDraggedForDelete(e, true)`, and `onlyStrokes` then
    /// removes every other hit before the deletion. The same moves of the
    /// delete tool's eraser (`forceOnlyStrokes` false) take the point.
    #[test]
    fn the_pens_eraser_takes_strokes_only_whatever_it_meets_first() {
        let src = "stroke1 = PenStroke((-3, 2), (-1, 2))\nC = (0, 2)\nD = (-2, 2.1)\n";
        let moves = [(0.0, 2.0), (-2.0, 2.0)];
        let mut app = app(src, Tool::PenStroke);
        app.erasing = true;
        app.wb.begin_rub();
        let took: Vec<bool> = moves
            .iter()
            .map(|&(x, y)| app.erase_strokes_at(&t(), at(x, y), 5.0))
            .collect();
        app.erasing = false;
        app.wb.end_drag(None, true);
        // C alone under the first square: nothing is taken; then the stroke
        // is cut and D, under the same square, stays
        assert_eq!(took, [false, true]);
        assert_eq!(labels(&app), ["stroke1", "C", "D"]);
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.wb.undo());
        assert_eq!(labels(&app), ["stroke1", "C", "D"]);
        assert_lines(&app, &[(-3.0, -1.0)]);

        // the delete tool's eraser on the same way takes what it met first
        let mut app = self::app(src, Tool::Delete);
        assert_eq!(rub(&mut app, &moves), [true, true]);
        assert_eq!(labels(&app), ["stroke1"]);
        assert_lines(&app, &[(-3.0, -2.2), (-1.8, -1.0)]);
    }

    /// Measured in the reference at 112919f: a stroke 12 thick is drawn 6 px
    /// wide, so the square of 20 px around a pointer 11 or 12 px above its
    /// line (y = 2.22, 2.24 at 50 px a unit) hits it and holds none of its
    /// points. `handleMouseDraggedForDelete` keeps every stroke it hits
    /// (`dragUpdateStore.addIfNotPresent`) before `deletePartOfPenStroke`,
    /// and `storeUndoAfterDrag` stores what was kept, changed or not: the
    /// stroke is exactly as it was and the drag is a step, whose undo leaves
    /// the point made before it. 14 and 16 px above (2.28, 2.32) the square
    /// misses the stroke and the drag is no step.
    #[test]
    fn a_stroke_that_the_pens_eraser_hits_and_does_not_cut_is_a_step() {
        let src = "A = (0, 0)\nstroke1 = PenStroke((-3, 2), (-1, 2))\n";
        let points = |app: &App| {
            let c = app.wb.construction();
            format!("{:?}", c.stroke(c.id("stroke1").expect("the stroke")))
        };
        let has_p = |app: &App| labels(app).iter().any(|label| label == "P");
        for (y, hit) in [(2.22, true), (2.24, true), (2.28, false), (2.32, false)] {
            let mut app = app(src, Tool::PenStroke);
            app.wb.run_line("SetLineThickness(stroke1, 12)").unwrap();
            app.wb.run_line("P = (2, 2)").unwrap();
            let c = app.wb.construction();
            let thickness = c.drawing_style(c.id("stroke1").unwrap()).line_thickness;
            assert_eq!(thickness, 12);
            let (depth, _) = app.wb.undo_depth();
            let (whole, journal) = (points(&app), app.wb.snapshot_text());
            app.erasing = true;
            app.wb.begin_rub();
            let took = app.erase_strokes_at(&t(), at(-1.6, y), 5.0);
            app.erasing = false;
            app.wb.end_drag(None, true);
            // nothing was cut or deleted: the stroke and the journal stay
            assert!(!took, "{y}");
            assert_eq!(points(&app), whole, "{y}");
            assert_eq!(app.wb.snapshot_text(), journal, "{y}");
            assert_lines(&app, &[(-3.0, -1.0)]);
            assert_eq!(
                app.wb.undo_depth(),
                (depth + usize::from(hit), 0),
                "{y}: a hit is a step"
            );
            // the first undo takes the step of the drag back, when it is one
            assert!(app.wb.undo(), "{y}");
            assert_eq!(has_p(&app), hit, "{y}: after the first undo");
            assert_eq!(points(&app), whole, "{y}");
            if hit {
                assert_eq!(app.wb.undo_depth(), (depth, 1), "{y}");
                assert!(app.wb.undo(), "{y}");
                assert!(!has_p(&app), "{y}: the second undo takes P");
                assert_eq!(points(&app), whole, "{y}");
            }
        }
    }

    /// The defined points of the stroke `stroke1`, with their codes.
    fn stroke_points(app: &App) -> Vec<Option<(f64, f64, u8)>> {
        let c = app.wb.construction();
        let stroke = c.stroke(c.id("stroke1").expect("the stroke")).unwrap();
        let point = |p: &geo_kernel::algo::stroke::StrokePoint| {
            p.is_defined().then(|| (p.x, p.y, p.segment.code()))
        };
        stroke.points.iter().map(point).collect()
    }

    /// Recorded from the reference: squares side by side share an edge, and
    /// the last bit of the edge says whether a rest is left there. The pen
    /// drew a line from (250, 100) to (350, 100) px and its secondary button
    /// goes along it by 20 px a move, once between the ends of the line and
    /// once through them.
    #[test]
    fn squares_side_by_side_leave_the_rests_of_the_reference() {
        let rests = [
            (
                [245.0, 260.0, 280.0, 300.0, 320.0, 340.0, 355.0],
                &[
                    [-2.600000000000003, -2.6000000000000028],
                    [-2.2000000000000024, -2.2000000000000024],
                    [-1.7999999999999998, -1.3999999999999992],
                ][..],
            ),
            (
                [250.0, 270.0, 290.0, 310.0, 330.0, 350.0, 351.0],
                &[[-2.399999999999998, -2.0]][..],
            ),
        ];
        for (moves, rests) in rests {
            let raw = "stroke1 = $penStrokeRaw(-3, 4, 1, -1, 4, 0)\n";
            let mut app = app(raw, Tool::PenStroke);
            app.erasing = true;
            app.wb.begin_rub();
            for x in moves {
                app.erase_strokes_at(&t(), (x, 100.0), 5.0);
            }
            app.wb.end_drag(None, true);
            let points = stroke_points(&app);
            assert_eq!(points.len(), 3 * rests.len(), "{points:?}");
            for (points, ends) in points.chunks(3).zip(rests) {
                let [Some(from), Some(to), None] = points else {
                    panic!("{points:?}");
                };
                assert_eq!((from.2, to.2), (1, 0));
                for ((x, y, _), end) in [from, to].into_iter().zip(ends) {
                    assert!((x - end).abs() <= 1e-9 && *y == 4.0, "{points:?}");
                }
            }
        }
    }

    /// Recorded: the style bar of the delete tool has three sizes
    /// (`EuclidianSettings.DELETE_SIZES`), and a file can state another one
    /// (`eraserSize`), whose square is a pixel longer to the right and down
    /// when it is odd.
    #[test]
    fn the_eraser_cuts_as_wide_as_its_square() {
        let file = |size: &str| {
            format!(
                "<geogebra format=\"5.0\"><euclidianView>{size}</euclidianView><construction>\
                 <expression label=\"stroke1\" exp=\"PenStroke[]\"/>\
                 <element type=\"penstroke\" label=\"stroke1\"><strokeBezierCoords \
                 val=\"-3,2,1,-1,2,0,NaN,NaN,0\"/></element></construction></geogebra>"
            )
        };
        let stated = "<eraserSize val=\"15\"/>";
        for (size, pick, ends) in [
            ("", None, (-2.14, -1.74)),
            ("", Some(ERASER_SIZES[0]), (-2.14, -1.74)),
            ("", Some(ERASER_SIZES[1]), (-2.34, -1.54)),
            ("", Some(ERASER_SIZES[2]), (-2.74, -1.14)),
            (stated, None, (-2.08, -1.78)),
            (stated, Some(ERASER_SIZES[0]), (-2.14, -1.74)),
            ("<eraserSize val=\"-3\"/>", None, (-2.14, -1.74)),
        ] {
            let mut wb = Workbench::default();
            wb.load_bytes(file(size).as_bytes(), "size.xml").unwrap();
            let mut app = App::new(wb, None);
            app.select_tool(Tool::Delete);
            if let Some(size) = pick {
                app.wb.set_eraser_size(size);
            }
            app.erasing = true;
            app.wb.begin_rub();
            for y in [170.0, 200.0, 230.0] {
                app.erase_at(&t(), (303.0, y), 5.0);
            }
            app.wb.end_drag(None, true);
            assert_lines(&app, &[(-3.0, ends.0), (ends.1, -1.0)]);
        }
    }

    /// Recorded: the eraser passes over what cannot be selected
    /// (`HitDetector.addIntersectionHits`) and takes what is locked.
    #[test]
    fn the_eraser_passes_over_what_cannot_be_selected() {
        let fixed = |app: &mut App, label: &str, flags: &str| {
            let line = format!("SetFixed({label}, {flags})");
            app.wb.run_line(&line).unwrap();
        };
        let points = format!("{PEN_LINE}C = (-2, 2.1)\nD = (-2, 1.9)\n");
        let mut passed = app(&points, Tool::Delete);
        fixed(&mut passed, "stroke1", "false, false");
        fixed(&mut passed, "C", "false, false");
        assert_eq!(rub(&mut passed, &[(-1.94, 2.0)]), [true]);
        assert_eq!(labels(&passed), ["stroke1", "C"]);
        assert_lines(&passed, &[(-3.0, -1.0)]);

        let mut locked = app(&format!("{PEN_LINE}D = (-2, 3)\n"), Tool::Delete);
        fixed(&mut locked, "stroke1", "true");
        fixed(&mut locked, "D", "true");
        let moves = [(-1.94, 3.0), (-1.94, 2.0)];
        assert_eq!(rub(&mut locked, &moves), [true, true]);
        assert_eq!(labels(&locked), ["stroke1"]);
        assert_lines(&locked, &[(-3.0, -2.14), (-1.74, -1.0)]);
    }

    /// A picture is never deleted by the eraser (`hits.removeImages()`).
    #[test]
    fn the_eraser_leaves_a_picture() {
        let mut app = app("Z = (-7, -5)\n", Tool::Delete);
        let png = geo_kernel::kernel::image::encode_png(2, 2, &[128; 12]).unwrap();
        let request = crate::editor::ImageRequest {
            corners: Vec::new(),
            at: (0.0, 0.0),
            scale: 0.5,
            yscale: 0.5,
            xmax: 8.0,
            ymax: 6.0,
        };
        let image = app.wb.insert_image(&request, png).unwrap();
        let c = app.wb.construction();
        let quad = c.image_quad_with_scales(image, 50.0, 50.0).unwrap();
        let centre = (
            quad.iter().map(|corner| corner[0]).sum::<f64>() / 4.0,
            quad.iter().map(|corner| corner[1]).sum::<f64>() / 4.0,
        );
        // the picture alone is under the pointer, away from its corners
        let pos = at(centre.0, centre.1);
        let met = hit::pick(c, &t(), pos, &reach(&app), None, |_| true);
        assert_eq!(met, Some(image));
        let (before, steps) = (labels(&app), app.wb.undo_depth());
        assert_eq!(rub(&mut app, &[centre]), [false]);
        assert_eq!(labels(&app), before);
        assert_eq!(app.wb.undo_depth(), steps);
    }

    /// A selection rectangle from the world point `from` to the world
    /// point `to`, after the pointer got there.
    fn selection(from: (f64, f64), to: (f64, f64)) -> Selection {
        let view = t();
        let mut s = Selection::start(view.world_to_screen(from.0, from.1));
        s.drag_to(view.world_to_screen(to.0, to.1));
        s
    }

    /// Whether the line `label` is the line `y = slope * x + offset`.
    fn is_line(app: &App, label: &str, slope: f64, offset: f64) -> bool {
        let c = app.wb.construction();
        let Some((a, b, k)) = c.value(c.id(label).expect("the line")).unit_line() else {
            return false;
        };
        [(0.0, offset), (1.0, slope + offset)]
            .iter()
            .all(|&(x, y)| (a * x + b * y + k).abs() < 1e-9)
    }

    /// The labels of the construction, without the unnamed helper objects
    /// (the list the fit line is made of stays unnamed).
    fn named(app: &App) -> Vec<String> {
        labels(app)
            .into_iter()
            .filter(|label| !label.starts_with('\0'))
            .collect()
    }

    /// Two points of `FitLineToolTest`: their line is `y = -2x + 1`.
    const TWO_POINTS: &str = "A = (1, -1)\nB = (2, -3)\n";
    /// Three points of `FitLineToolTest`: their line is `y = -3x + 4`.
    const FIT_POINTS: &str = "A = (2, -2)\nB = (3, -5)\nC = (4, -8)\n";

    /// The fit line tool's rectangle (`FitLineToolTest.fitLineToolTwoPointsBySelectionRectangle`,
    /// `fitLineToolSelectionRectangle`): the points whose drawn discs lie
    /// inside it make one line, `FitLine({...})`, as one undo step
    /// (`processSelectionRectangle`, `MODE_FITLINE`).
    #[test]
    fn fit_line_rectangle_makes_one_line_of_the_enclosed_points_as_one_undo_step() {
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -0.5), (2.5, -3.5)));
        assert_eq!(named(&app), ["A", "B", "f"]);
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B})"));
        assert!(is_line(&app, "f", -2.0, 1.0), "y = -2x + 1");
        assert!(app.tool_error.is_none());
        assert!(app.tool.picks().is_empty());
        assert_eq!(app.wb.undo_depth(), (1, 0));
        assert!(app.undo());
        assert_eq!(named(&app), ["A", "B"]);
        assert!(!app.can_undo());
        assert!(app.redo());
        assert_eq!(named(&app), ["A", "B", "f"]);
        assert!(is_line(&app, "f", -2.0, 1.0));

        let mut app = self::app(FIT_POINTS, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((1.0, -1.0), (10.0, -10.0)));
        assert_eq!(named(&app), ["A", "B", "C", "f"]);
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B, C})"));
        assert!(is_line(&app, "f", -3.0, 4.0), "y = -3x + 4");
        assert_eq!(app.wb.undo_depth(), (1, 0));
    }

    /// `fitLineToolSinglePointSelectionRectangleDoesNotCreateLine`: "Fit
    /// line is available from more than 1 point". A rectangle with fewer
    /// makes nothing, shows no error, leaves no undo step, and the pick
    /// made by a click before is gone (`clearSelections`, `hits.clear()`).
    #[test]
    fn fit_line_rectangle_needs_two_points_and_drops_earlier_picks() {
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        // A click picks the first point and waits.
        click_tool(&mut app, 1.0, -1.0);
        assert_eq!(picks(&app), ["A"]);
        app.fit_line_rectangle(&t(), &selection((0.5, -1.5), (1.5, -0.5)));
        assert!(app.tool.picks().is_empty(), "the rectangle cleared it");
        assert_eq!(named(&app), ["A", "B"]);
        assert!(app.tool_error.is_none());
        assert_eq!(app.wb.undo_depth(), (0, 0));
        app.fit_line_rectangle(&t(), &selection((-2.0, 2.0), (-1.0, 1.0)));
        assert_eq!(named(&app), ["A", "B"]);
        assert!(app.tool_error.is_none());
        assert_eq!(app.wb.undo_depth(), (0, 0));
        // The tool goes on: two clicks make the line.
        click_tool(&mut app, 1.0, -1.0);
        click_tool(&mut app, 2.0, -3.0);
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B})"));
    }

    /// `fitLine` selects at most 999 points (`addSelectedPoint(hits, 999,
    /// ..)`): a rectangle around a thousand picks one of them, the free
    /// point made last (`chooseGeo`), makes no line, and a click on a
    /// second point makes the line of the two.
    #[test]
    fn fit_line_rectangle_over_a_thousand_points_picks_one() {
        let points = |n: i32| {
            let mut src = String::from("B = (5, 1)\n");
            for i in 0..n {
                let (x, y) = (
                    1.0 + f64::from(i % 40) * 0.05,
                    -1.0 - f64::from(i / 40) * 0.05,
                );
                src.push_str(&format!("P_{{{i}}} = ({x}, {y})\n"));
            }
            src
        };
        let mut app = self::app(&points(1000), Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -0.5), (3.5, -2.5)));
        assert_eq!(picks(&app), ["P_{999}"]);
        assert_eq!(app.wb.undo_depth(), (0, 0));
        assert!(app.wb.definition("f").is_none());
        click_tool(&mut app, 5.0, 1.0);
        assert_eq!(app.wb.definition("f"), Some("FitLine({P_{999}, B})"));
        // 999 points make their line.
        let mut app = self::app(&points(999), Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -0.5), (3.5, -2.5)));
        assert!(app
            .wb
            .definition("f")
            .is_some_and(|d| d.starts_with("FitLine({P_{0}, ")));
    }

    /// The fit line rectangle removes what is not a point as the relation
    /// rectangle does, skipping the object after each one it removes; a
    /// segment that stays takes its end points out (`removeParentPoints`),
    /// and the line is fitted to the points left.
    #[test]
    fn fit_line_rectangle_skips_the_object_after_a_removed_one() {
        let src = "A = (1, -1)\nB = (2, -3)\nC = (3, -5)\nD = (3.2, -5.2)\n\
                   s = Segment(A, B)\nu = Segment(A, B)";
        let mut app = self::app(src, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -0.5), (3.5, -5.5)));
        assert_eq!(app.wb.definition("f"), Some("FitLine({C, D})"));
    }

    /// `fitLineToolSelectionRectangleIgnoresNonPoints`: objects that are
    /// not 2D points are left out of the hits, wherever they lie.
    #[test]
    fn fit_line_rectangle_ignores_objects_that_are_not_points() {
        let src = "A = (1, -1)\nB = (2, -3)\nC = (3, -5)\n\
                   c: (x - 2)^2 + (y + 3)^2 = 0.25\nf = Line(A, B)\nv = Vector(A, B)\n";
        let mut app = self::app(src, Tool::FitLine);
        assert_eq!(
            app.wb
                .construction()
                .kind(app.wb.construction().id("c").unwrap()),
            Kind::Conic
        );
        app.fit_line_rectangle(&t(), &selection((0.5, -0.5), (3.5, -5.5)));
        assert_eq!(named(&app), ["A", "B", "C", "c", "f", "v", "g"]);
        assert_eq!(app.wb.definition("g"), Some("FitLine({A, B, C})"));
        assert!(is_line(&app, "g", -2.0, 1.0));
        assert_eq!(app.wb.undo_depth(), (1, 0));
    }

    /// A point is inside with its whole drawn disc (`DrawPoint.isInside`),
    /// which has the radius of its point size; a hidden or an undefined
    /// one is not drawn and never inside; a fixed one or one that may not
    /// be selected is inside all the same (`setHits(rect)` asks neither).
    #[test]
    fn fit_line_rectangle_takes_a_point_with_its_whole_disc() {
        // A is at 50 px per unit: its disc of 5 px spans 0.9 to 1.1.
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.899, -3.5), (2.5, -0.899)));
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B})"));
        // The edge of the rectangle cuts the disc: A is out.
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.92, -3.5), (2.5, -0.899)));
        assert_eq!(named(&app), ["A", "B"]);
        // A point size of 9 widens the disc to 0.18.
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        app.wb
            .edit_property(&["B".into()], Field::PointSize, "9", None)
            .unwrap();
        app.fit_line_rectangle(&t(), &selection((0.899, -3.5), (2.2, -0.899)));
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B})"));
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        app.wb
            .edit_property(&["B".into()], Field::PointSize, "9", None)
            .unwrap();
        app.fit_line_rectangle(&t(), &selection((0.899, -3.5), (2.17, -0.899)));
        assert_eq!(named(&app), ["A", "B"]);

        // Hidden, undefined, fixed and not selectable.
        let src = "A = (1, -1)\nB = (2, -3)\nC = (3, -5)\nD = (3.5, -5.5)\nE = (sqrt(-1), 0)\n";
        let mut app = self::app(src, Tool::FitLine);
        let c = app.wb.construction();
        assert!(!c.value(c.id("E").unwrap()).is_defined());
        let c = c.id("C").unwrap();
        app.wb.toggle_visible(c);
        app.wb
            .edit_property(&["A".into()], Field::Fixed, "true", None)
            .unwrap();
        app.wb
            .edit_property(&["D".into()], Field::Selectable, "false", None)
            .unwrap();
        app.fit_line_rectangle(&t(), &selection((0.5, -6.0), (4.5, 0.5)));
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B, D})"));
        assert!(app.tool_error.is_none());
    }

    /// The points go into the list in drawing order (`getAllDrawableList`):
    /// by layer, then as they were made.
    #[test]
    fn fit_line_rectangle_lists_the_points_in_drawing_order() {
        let mut app = self::app("C = (3, -5)\nA = (1, -1)\nB = (2, -3)\n", Tool::FitLine);
        app.wb
            .edit_property(&["C".into()], Field::Layer, "1", None)
            .unwrap();
        app.fit_line_rectangle(&t(), &selection((0.5, -6.0), (4.0, -0.5)));
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B, C})"));
        // Made the other way round, they come the other way round.
        let mut app = self::app("B = (2, -3)\nA = (1, -1)\nC = (3, -5)\n", Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -6.0), (4.0, -0.5)));
        assert_eq!(app.wb.definition("f"), Some("FitLine({B, A, C})"));
    }

    /// A list of points that is the only thing inside is the line's input
    /// as it is (`FitLine(list)`); a list among points is not a point and
    /// is left out.
    #[test]
    fn fit_line_rectangle_takes_a_lone_list_and_leaves_a_list_among_points_out() {
        // A list of its own points starts hidden.
        let list = "l = {(1, -1), (2, -3), (3, -5)}\nSetVisibleInView(l, 1, true)\n";
        let mut app = self::app(list, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -6.0), (4.0, -0.5)));
        assert_eq!(named(&app), ["l", "f"]);
        assert_eq!(app.wb.definition("f"), Some("FitLine(l)"));
        assert!(is_line(&app, "f", -2.0, 1.0));
        assert_eq!(app.wb.undo_depth(), (1, 0));
        // Partly outside: the list is not inside, and its points are no
        // objects of their own, so nothing is.
        let mut app = self::app(list, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -6.0), (2.5, -0.5)));
        assert_eq!(named(&app), ["l"]);
        // A list with a segment inside the rectangle is not alone, and there
        // are no points.
        let mut app = self::app(
            &format!("{list}s = Segment((1, -2), (2, -2))\n"),
            Tool::FitLine,
        );
        app.fit_line_rectangle(&t(), &selection((0.5, -6.0), (4.0, -0.5)));
        assert_eq!(app.wb.undo_depth(), (0, 0));
        assert!(!named(&app).contains(&"f".to_owned()));
        // A list of named points lies inside with them, but it is not a
        // point: the points make the line.
        let mut app = self::app("A = (1, -1)\nB = (2, -3)\nl = {A, B}\n", Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((0.5, -4.0), (3.0, -0.5)));
        assert_eq!(named(&app), ["A", "B", "l", "f"]);
        assert_eq!(app.wb.definition("f"), Some("FitLine({A, B})"));
    }

    /// The line of the points of the rectangle runs in the kernel like any
    /// other line: it follows the points, and the saved script brings it
    /// back.
    #[test]
    fn fit_line_from_a_rectangle_is_live_and_survives_a_save() {
        let mut app = self::app(FIT_POINTS, Tool::FitLine);
        app.fit_line_rectangle(&t(), &selection((1.0, -1.0), (10.0, -10.0)));
        assert!(is_line(&app, "f", -3.0, 4.0));
        let c = app.wb.construction().id("C").unwrap();
        assert!(app.wb.move_point(c, 4.0, -7.0));
        assert!(is_line(&app, "f", -2.5, 17.0 / 6.0), "C moved to (4, -7)");
        let script = app.wb.snapshot_text();
        let mut again = Workbench::default();
        assert!(again.restore_text(&script).unwrap().is_empty());
        let c = again.construction();
        let Some((a, b, k)) = c.value(c.id("f").expect("the line")).unit_line() else {
            panic!("f is not a line");
        };
        for &(x, y) in &[(0.0, 17.0 / 6.0), (1.0, 1.0 / 3.0)] {
            assert!((a * x + b * y + k).abs() < 1e-9, "({x}, {y})");
        }
        let bytes = app.wb.export_ggb(None).unwrap();
        app.wb.load_bytes(&bytes, "fit.ggb").unwrap();
        assert!(is_line(&app, "f", -2.5, 17.0 / 6.0));
    }

    /// A band of `count` points in rows 0.06 apart, 100 per row, as a
    /// script; the band's middle row is its `mean`.
    fn band(count: usize) -> String {
        let mut src = String::new();
        for k in 0..count {
            let x = -8.0 + (k % 100) as f64 * 0.16;
            let y = -6.0 + (k / 100) as f64 * 0.06;
            src.push_str(&format!("P_{{{k}}} = ({x}, {y})\n"));
        }
        src
    }

    /// Thousands of points inside the rectangle are more than `fitLine`
    /// selects (`addSelectedPoint(hits, 999, ..)`): 2,000 and 20,000 points
    /// leave the free point made last picked, make no line and record no
    /// step.
    #[test]
    fn fit_line_rectangle_with_thousands_of_points() {
        for count in [2000usize, 20_000] {
            let mut app = self::app(&band(count), Tool::FitLine);
            let before = app.wb.construction().len();
            app.fit_line_rectangle(&t(), &selection((-9.0, -7.0), (9.0, 6.2)));
            assert!(app.tool_error.is_none(), "{count} points");
            assert_eq!(picks(&app), [format!("P_{{{}}}", count - 1)]);
            assert_eq!(app.wb.construction().len(), before);
            assert_eq!(app.wb.undo_depth(), (0, 0));
        }
    }

    /// A line of the tool the kernel refuses (here one that names an object
    /// that does not exist) leaves nothing behind, shows the kernel's
    /// message and records no step, like any other tool line.
    #[test]
    fn a_refused_fit_line_shows_the_kernel_message_and_leaves_nothing() {
        let mut app = self::app(TWO_POINTS, Tool::FitLine);
        click_tool(&mut app, 1.0, -1.0);
        app.apply_outcome(Outcome::Run(vec!["f = FitLine({A, Z})".into()]));
        assert_eq!(
            app.tool_error.as_deref(),
            Some("Zła liczba argumentów polecenia `FitLine`")
        );
        assert!(app.tool.picks().is_empty());
        assert_eq!(named(&app), ["A", "B"]);
        assert_eq!(app.wb.undo_depth(), (0, 0));
    }
}

#[cfg(test)]
#[path = "toolpress/axis_tests.rs"]
mod axis_tests;
