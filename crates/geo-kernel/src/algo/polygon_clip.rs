// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdIntersectPath.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectPathLinePolygon.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectPolyLineConicRegion.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectSegmentConicRegion.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPolygonOperation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPolygonDifference.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoPolygonUnion.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::clipper::{self, ClipType};
use super::conic_nd::ConicType;
use super::intersect::conics::on_part;
use super::intersect::{line_conic_points, normalized_coefficients};
use super::path::{conic_contains, part_contains, polygon_contains};
use super::{conic_object, Parents, CARRIERS, CONIC_OBJECTS};
use crate::expr::IntersectionWork;
use crate::script::object;
use crate::tol::{MIN_PRECISION, STANDARD_PRECISION};
use crate::{Construction, Error, Id, Kind, Value};
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

type XY = (f64, f64);
type Edge = (XY, XY);

const CONIC_CLIP_PATHS: &[Kind] = &[Kind::Polygon, Kind::PolyLine, Kind::Segment];
/// Work reserved per collected vertex, including at most two conic roots,
/// two closure cuts and the resulting segments.
const CONIC_PATH_VERTEX_WORK: u64 = 32;
const MAX_CONIC_PATH_OUTPUTS: usize = crate::expr::MAX_ELEMENTS as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipMode {
    Carrier,
    Conic,
    Intersection,
    /// `Union(polygon, polygon)`: `AlgoPolygonUnion` with `PolyOperation.UNION`
    Union,
    Difference,
    SymmetricDifference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipOutput {
    Polygon,
    Point,
    Edge,
    Segment,
}

/// An output slot of polygon clipping. Labels attach to the slots at creation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClipDef {
    first: Id,
    second: Id,
    flag: Option<NonZeroU32>,
    index: u32,
    mode: ClipMode,
    output: ClipOutput,
}

#[derive(Default)]
pub(crate) struct ClipCache {
    segments: Mutex<HashMap<[Id; 2], Arc<[Edge]>>>,
    rings: Mutex<HashMap<ClipDef, Arc<[Vec<XY>]>>>,
}

impl ClipCache {
    pub(crate) fn clear(&mut self) {
        self.segments.get_mut().expect("path clip cache").clear();
        self.rings.get_mut().expect("polygon overlay cache").clear();
    }
}

impl ClipDef {
    pub(crate) fn parse(c: &Construction, func: &str, args: &[&str]) -> Result<Self, String> {
        let (a, b, xor) = match (func, args) {
            (
                "IntersectPath" | "IntersectionPaths" | "IntersectRegion" | "Difference" | "Union",
                [a, b],
            ) => (*a, *b, None),

            ("Difference", [a, b, xor]) => (*a, *b, Some(*xor)),
            _ => return Err(format!("`{func}` does not take {} argument(s)", args.len())),
        };
        let (mut first, mut second) = (object(c, a)?, object(c, b)?);
        let mut flag = None;
        let mode = if matches!(func, "Difference" | "Union") {
            // `CmdUnion` has two forms only, two lists or two polygons;
            // the list union is made by the expression engine.
            c.expect(first, &[Kind::Polygon])
                .map_err(|e| e.to_string())?;
            c.expect(second, &[Kind::Polygon])
                .map_err(|e| e.to_string())?;
            if func == "Union" {
                ClipMode::Union
            } else {
                match xor {
                    None | Some("false") => ClipMode::Difference,
                    Some("true") => ClipMode::SymmetricDifference,
                    Some(label) => {
                        let id = object(c, label)?;
                        c.expect(id, &[Kind::Boolean]).map_err(|e| e.to_string())?;
                        flag = u32::try_from(id.index())
                            .ok()
                            .and_then(|n| n.checked_add(1))
                            .and_then(NonZeroU32::new);
                        if flag.is_none() {
                            return Err("the Boolean handle is out of range".into());
                        }
                        ClipMode::Difference
                    }
                }
            }
        } else if CONIC_OBJECTS.contains(&c.kind(first))
            && CONIC_CLIP_PATHS.contains(&c.kind(second))
        {
            (first, second) = (second, first);
            ClipMode::Conic
        } else if CONIC_CLIP_PATHS.contains(&c.kind(first))
            && CONIC_OBJECTS.contains(&c.kind(second))
        {
            ClipMode::Conic
        } else {
            if c.kind(first) != Kind::Polygon {
                (first, second) = (second, first);
            }
            c.expect(first, &[Kind::Polygon])
                .map_err(|e| e.to_string())?;
            match c.kind(second) {
                Kind::Polygon => ClipMode::Intersection,
                kind if CARRIERS.contains(&kind) => ClipMode::Carrier,
                _ => return Err("`IntersectPath` needs two polygons, a polygon and a carrier, or a segment, polyline or polygon and a conic".into()),
            }
        };
        let output = if matches!(mode, ClipMode::Carrier | ClipMode::Conic) {
            ClipOutput::Segment
        } else {
            ClipOutput::Polygon
        };
        Ok(Self {
            first,
            second,
            flag,
            index: 0,
            mode,
            output,
        })
    }

    pub(crate) fn flag(self) -> Option<Id> {
        self.flag.map(|id| Id(id.get() as usize - 1))
    }

    pub(crate) fn kind(self) -> Kind {
        match self.output {
            ClipOutput::Polygon => Kind::Polygon,
            ClipOutput::Point => Kind::Point,
            ClipOutput::Edge | ClipOutput::Segment => Kind::Segment,
        }
    }

    pub(crate) fn parents(self) -> Parents {
        if let Some(id) = self.flag() {
            Parents::of(&[self.first, self.second, id])
        } else {
            Parents::of(&[self.first, self.second])
        }
    }

    pub(crate) fn check(self, c: &Construction) -> Result<(), Error> {
        c.expect(
            self.first,
            if self.mode == ClipMode::Conic {
                CONIC_CLIP_PATHS
            } else {
                &[Kind::Polygon]
            },
        )?;
        c.expect(
            self.second,
            match self.mode {
                ClipMode::Carrier => CARRIERS,
                ClipMode::Conic => CONIC_OBJECTS,
                _ => &[Kind::Polygon],
            },
        )?;
        if let Some(flag) = self.flag() {
            c.expect(flag, &[Kind::Boolean])?;
        }
        Ok(())
    }

    pub(crate) fn is_carrier(self) -> bool {
        self.mode == ClipMode::Carrier
    }

    /// The place of a part of a clipped path.
    pub(crate) fn part(self) -> Option<u32> {
        (self.output == ClipOutput::Segment).then_some(self.index)
    }

    pub(crate) fn is_conic(self) -> bool {
        self.mode == ClipMode::Conic
    }

    /// A line can have at most three inside intervals after cutting at two
    /// conic intersections and two closure edges. Saved labels can outnumber
    /// the currently defined intervals.
    pub(crate) fn output_capacity(self, c: &Construction) -> usize {
        if c.kind(self.first) == Kind::Segment {
            3
        } else {
            MAX_CONIC_PATH_OUTPUTS
        }
    }

    pub(crate) fn slot(self, output: ClipOutput, index: usize) -> Self {
        Self {
            output,
            index: index as u32,
            ..self
        }
    }

    pub(crate) fn rings(self, c: &Construction) -> Arc<[Vec<XY>]> {
        let key = self.slot(ClipOutput::Polygon, 0);
        let cache = &c.clips.rings;
        if let Some(rings) = cache.lock().expect("polygon overlay cache").get(&key) {
            return Arc::clone(rings);
        }
        // An input can itself be a clipped polygon. Release the lock before
        // fetching its vertices so its own overlay can use this cache.
        let rings = self.overlay(c).unwrap_or_default().into();
        cache
            .lock()
            .expect("polygon overlay cache")
            .insert(key, Arc::clone(&rings));
        rings
    }

    fn overlay(self, c: &Construction) -> Option<Vec<Vec<XY>>> {
        let mode = if self.flag().is_some_and(|i| c.value(i) == Value::Bool(true)) {
            ClipMode::SymmetricDifference
        } else {
            self.mode
        };
        let a = c.vertices(self.first);
        let b = c.vertices(self.second);
        let work = IntersectionWork::new();
        let vertices = a.len() as u64 + b.len() as u64;
        if !work.charge(2 * vertices) {
            return None;
        }
        let a = a.collect::<Option<Vec<_>>>()?;
        let b = b.collect::<Option<Vec<_>>>()?;
        overlay(&a, &b, mode, &work)
    }

    pub(crate) fn vertices(self, c: &Construction) -> Option<Vec<XY>> {
        self.rings(c).get(self.index as usize).cloned()
    }

    /// The number of labelled outputs of a clip of two polygons:
    /// its polygons, their points and their edges. An empty result keeps one
    /// polygon and one point (`AlgoPolygonOperation` keeps the sizes at one);
    /// its unlabelled edge is allocated separately.
    pub(crate) fn region_counts(self, c: &Construction) -> [usize; 3] {
        let rings = self.rings(c);
        let vertices: usize = rings.iter().map(Vec::len).sum();
        [rings.len().max(1), vertices.max(1), vertices]
    }

    /// A bounded graphics query uses computed contours without recomputing an overlay.
    pub(crate) fn cached_vertices_with_work(
        self,
        c: &Construction,
        work_left: &mut usize,
    ) -> Option<Option<Vec<XY>>> {
        let key = self.slot(ClipOutput::Polygon, 0);
        let rings = c.clips.rings.lock().expect("polygon overlay cache");
        let Some(vertices) = rings.get(&key)?.get(self.index as usize) else {
            return Some(None);
        };
        *work_left = work_left.checked_sub(vertices.len())?;
        Some(Some(vertices.clone()))
    }

    pub(crate) fn segments(self, c: &Construction) -> Arc<[Edge]> {
        let key = [self.first, self.second];
        let cache = &c.clips.segments;
        if let Some(segments) = cache.lock().expect("path clip cache").get(&key) {
            return Arc::clone(segments);
        }
        let segments = if self.mode == ClipMode::Conic {
            conic_segments(c, self.first, self.second)
        } else {
            carrier_segments(c, self.first, self.second).unwrap_or_default()
        };
        let segments = segments.into();
        cache
            .lock()
            .expect("path clip cache")
            .insert(key, Arc::clone(&segments));
        segments
    }

    pub(crate) fn compute(self, c: &Construction) -> Option<Value> {
        let index = self.index as usize;
        match self.output {
            ClipOutput::Polygon => Some(Value::Polygon {
                area: area(&self.vertices(c)?),
            }),
            ClipOutput::Point => {
                let &(x, y) = self.rings(c).iter().flatten().nth(index)?;
                Some(Value::Point { x, y })
            }
            ClipOutput::Edge => self
                .rings(c)
                .iter()
                .flat_map(|ring| edges(ring))
                .nth(index)
                .map(segment),
            ClipOutput::Segment => self.segments(c).get(index).copied().map(segment),
        }
    }
}

fn segment(((x1, y1), (x2, y2)): Edge) -> Value {
    Value::Segment { x1, y1, x2, y2 }
}

fn edges(vertices: &[XY]) -> impl Iterator<Item = Edge> + '_ {
    vertices
        .iter()
        .copied()
        .zip(vertices.iter().copied().cycle().skip(1))
}

fn add(a: XY, b: XY) -> XY {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: XY, b: XY) -> XY {
    (a.0 - b.0, a.1 - b.1)
}

fn scale(a: XY, t: f64) -> XY {
    (t * a.0, t * a.1)
}

fn dot(a: XY, b: XY) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn cross(a: XY, b: XY) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn near(a: XY, b: XY) -> bool {
    (a.0 - b.0).abs().max((a.1 - b.1).abs()) < STANDARD_PRECISION
}

fn cuts_on_line(origin: XY, dir: XY, (a, b): Edge, cuts: &mut Vec<f64>) {
    let offset = sub(a, origin);
    let edge = sub(b, a);
    let denom = cross(dir, edge);
    if denom.abs() < STANDARD_PRECISION {
        if cross(offset, dir).abs() < STANDARD_PRECISION {
            let norm = dot(dir, dir);
            cuts.extend([dot(offset, dir) / norm, dot(sub(b, origin), dir) / norm]);
        }
    } else {
        let other = cross(offset, dir) / denom;
        if (-STANDARD_PRECISION..=1.0 + STANDARD_PRECISION).contains(&other) {
            cuts.push(cross(offset, edge) / denom);
        }
    }
}

fn restrict(cuts: &mut Vec<f64>, min: f64, max: f64) {
    cuts.retain(|t| t.is_finite() && min <= *t && *t <= max);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < STANDARD_PRECISION);
}

/// Intersect intervals along the carrier and combine consecutive inside intervals.
fn carrier_segments(c: &Construction, polygon: Id, line: Id) -> Option<Vec<Edge>> {
    let vertices = c.vertices(polygon);
    let count = vertices.size_hint().0 as u64;
    let work = IntersectionWork::new();
    if !work.charge(count.saturating_mul(3)) {
        return None;
    }
    let vertices = vertices.collect::<Option<Vec<_>>>()?;
    carrier(c.value(line), &vertices, &work)
}

fn carrier(line: Value, polygon: &[XY], work: &IntersectionWork) -> Option<Vec<Edge>> {
    let (origin, dir, min, max) = match line {
        Value::Line { a, b, c } => {
            let origin = if a.abs() > b.abs() {
                (-c / a, 0.0)
            } else {
                (0.0, -c / b)
            };
            (origin, (b, -a), f64::NEG_INFINITY, f64::INFINITY)
        }
        Value::Ray { x, y, a, b, .. } => ((x, y), (b, -a), 0.0, f64::INFINITY),
        Value::Segment { x1, y1, x2, y2 } => ((x1, y1), (x2 - x1, y2 - y1), 0.0, 1.0),
        _ => return Some(Vec::new()),
    };
    if dir == (0.0, 0.0) {
        return Some(Vec::new());
    }
    let mut cuts = vec![min, max];
    for edge in edges(polygon) {
        cuts_on_line(origin, dir, edge, &mut cuts);
    }
    let count = cuts.len() as u64;
    if !work.charge(count * u64::from(count.ilog2() + 1)) {
        return None;
    }
    restrict(&mut cuts, min, max);
    if !work.charge(cuts.len().saturating_sub(1) as u64 * (polygon.len() as u64 + 1)) {
        return None;
    }
    let mut segments: Vec<Edge> = Vec::new();
    let along = |t| add(origin, scale(dir, t));
    for interval in cuts.windows(2) {
        let (a, b) = (interval[0], interval[1]);
        if polygon_contains(polygon, along(a.midpoint(b))) {
            let start = along(a);
            let end = along(b);
            if let Some(last) = segments.last_mut() {
                if near(last.1, start) {
                    last.1 = end;
                    continue;
                }
            }
            segments.push((start, end));
        }
    }
    Some(segments)
}

fn conic_segments(c: &Construction, path: Id, id: Id) -> Vec<Edge> {
    let Some(d) = conic_object(c, id).filter(|d| d.defined) else {
        return Vec::new();
    };
    let arc = c.arc(id);
    let inside = |p| conic_contains(&d, p) && arc.as_ref().is_none_or(|a| part_contains(a, p));
    let mut result = Vec::new();
    let kind = c.kind(path);
    let work = IntersectionWork::new();
    let vertices;
    let path_edges: Box<dyn Iterator<Item = Edge>> = match kind {
        Kind::Segment => {
            let Value::Segment { x1, y1, x2, y2 } = c.value(path) else {
                return result;
            };
            Box::new(std::iter::once(((x1, y1), (x2, y2))))
        }
        Kind::PolyLine | Kind::Polygon => {
            let points = c.vertices(path);
            let count = points.size_hint().0;
            if !work.charge(CONIC_PATH_VERTEX_WORK.saturating_mul(count as u64)) {
                return result;
            }
            vertices = points.collect::<Vec<_>>();
            if kind == Kind::Polygon && vertices.iter().any(Option::is_none) {
                return result;
            }
            let points = vertices.iter().copied();
            let count = if kind == Kind::Polygon {
                count
            } else {
                count.saturating_sub(1)
            };
            Box::new(
                points
                    .clone()
                    .zip(points.cycle().skip(1))
                    .take(count)
                    .filter_map(|(p, q)| p.zip(q)),
            )
        }
        _ => return result,
    };
    let mut cuts = Vec::with_capacity(4);
    let mut closure = Vec::with_capacity(2);
    for (p, end) in path_edges {
        let dir = sub(end, p);
        if dir == (0.0, 0.0) {
            if inside(p) {
                result.push((p, end));
            }
            continue;
        }
        let (u, v) = dir;
        let line = normalized_coefficients([-v, u, cross(p, end)]);
        let parameter = |q| {
            let (x, y) = sub(q, p);
            if u.abs() > v.abs() {
                x / u
            } else {
                y / v
            }
        };
        let along = |t| add(p, scale(dir, t));
        cuts.clear();
        cuts.extend(
            line_conic_points(
                line,
                &d.matrix,
                d.ty == ConicType::DoubleLine,
                MIN_PRECISION,
            )
            .into_iter()
            .flatten()
            .filter(|&q| {
                arc.as_ref()
                    .map_or_else(|| d.on_full_conic(q, MIN_PRECISION), |a| on_part(a, q))
            })
            .map(parameter)
            .filter(|t| (-MIN_PRECISION..=1.0 + MIN_PRECISION).contains(t)),
        );
        if let Some(arc) = arc.as_ref().filter(|_| d.ty == ConicType::Circle) {
            let [cx, cy] = d.midpoint;
            let r = d.half_axes[0];
            let endpoint = |t: f64| (cx + r * t.cos(), cy + r * t.sin());
            let a = endpoint(arc.start);
            let b = endpoint(arc.end);
            closure.clear();
            if arc.sector {
                closure_cut(p, dir, ((cx, cy), a), &mut closure);
                closure_cut(p, dir, ((cx, cy), b), &mut closure);
            } else {
                closure_cut(p, dir, (a, b), &mut closure);
            }
            closure.retain(|&t| {
                let q = along(t);
                cuts.iter().all(|&root| {
                    let delta = sub(along(root), q);
                    dot(delta, delta) >= STANDARD_PRECISION
                })
            });
            cuts.extend(closure.iter().copied());
        }
        // Keep the input endpoints in place even when a root accepted with
        // endpoint slack lies just outside the segment.
        cuts.sort_by(f64::total_cmp);
        let cut_count = cuts.len();
        let mut start = 0.0;
        for t in cuts.iter().copied().chain(std::iter::once(1.0)) {
            let (a, b) = (along(start), along(t));
            let (dx, dy) = sub(b, a);
            if (cut_count == 0 || dx.hypot(dy) >= STANDARD_PRECISION)
                && inside(along(start.midpoint(t)))
            {
                result.push((a, b));
                if cut_count == 1 {
                    break;
                }
            }
            start = t;
        }
    }
    if result.len() > MAX_CONIC_PATH_OUTPUTS {
        return Vec::new();
    }
    result
}

fn closure_cut(origin: XY, dir: XY, (a, b): Edge, cuts: &mut Vec<f64>) {
    let edge = sub(b, a);
    let offset = sub(a, origin);
    let denominator = cross(dir, edge);
    let t = cross(offset, edge) / denominator;
    let u = cross(offset, dir) / denominator;
    let on_segment = |t: f64, (x, y): XY| {
        t.is_finite() && (t - t.clamp(0.0, 1.0)).abs() * x.hypot(y) < STANDARD_PRECISION
    };
    if on_segment(t, dir) && on_segment(u, edge) {
        cuts.push(t);
    }
}

fn area(ring: &[XY]) -> f64 {
    edges(ring).map(|(p, q)| cross(p, q)).sum::<f64>() / 2.0
}

/// `AlgoPolygonOperation.compute`: the contours of the clip of the subject
/// `a` with the clip `b`, by GeoGebra's Clipper and in its order (see
/// [`super::clipper`]). Undefined when the clip fails or exceeds the work
/// budget.
fn overlay(a: &[XY], b: &[XY], mode: ClipMode, work: &IntersectionWork) -> Option<Vec<Vec<XY>>> {
    let clip_type = match mode {
        ClipMode::Intersection => ClipType::Intersection,
        ClipMode::Union => ClipType::Union,
        ClipMode::Difference => ClipType::Difference,
        ClipMode::SymmetricDifference => ClipType::Xor,
        // The carrier and conic modes clip a path against a region and
        // give segment outputs.
        ClipMode::Carrier | ClipMode::Conic => return None,
    };
    clipper::overlay(a, b, clip_type, work)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{algo::polygon::PolygonDef, expr, script, Def};

    #[test]
    fn an_empty_polygon_clip_keeps_the_point_and_edge_slots() {
        // The initial snapshot of misc-alias-003 records an undefined
        // polygon and an undefined point, with no labelled segment.
        let mut c = script::load(
            "A = (0, 0)\nB = (2, 0)\nC = (1, 2)\nD = (5, 5)\nE = (7, 5)\nF = (6, 7)\np = Polygon(A, B, C)\nq = Polygon(D, E, F)",
        )
        .unwrap();
        let before = c.len();
        let clip = script::exec(&mut c, "r = IntersectRegion(p, q)")
            .unwrap()
            .unwrap();
        let point = c.id("G").expect("the labelled point of the empty clip");
        assert_eq!(c.kind(clip), Kind::Polygon);
        assert_eq!(c.kind(point), Kind::Point);
        assert_eq!(
            (c.value(clip), c.value(point)),
            (Value::Undefined, Value::Undefined)
        );
        assert_eq!(c.len() - before, 3);
        let edge = c
            .ids_from(before)
            .find(|&id| c.output_owner(id) == Some(clip) && c.kind(id) == Kind::Segment)
            .expect("the unlabelled segment of the empty clip");
        assert!(c.label(edge).starts_with('\0'));
        assert_eq!(c.value(edge), Value::Undefined);
        c.move_point(c.id("D").unwrap(), 0.25, 0.25).unwrap();
        assert!(matches!(c.value(edge), Value::Segment { .. }));
    }

    #[test]
    fn polygon_conic_outputs_share_the_clip_until_the_next_update() {
        let mut c = script::load("A = (0, 0)\nB = (4, 0)\nD = (0, 4)\np = Polygon(A, B, D)\nO = (1, 1)\nk = Circle(O, 3)").unwrap();
        let clip = ClipDef::parse(&c, "IntersectPath", &["p", "k"]).unwrap();
        let before = expr::work_done();
        let segments = clip.segments(&c);
        assert!(expr::work_done() > before);
        assert!(segments.len() >= 2);
        let after = expr::work_done();
        for (i, edge) in segments.iter().enumerate() {
            assert_eq!(
                clip.slot(ClipOutput::Segment, i).compute(&c),
                Some(segment(*edge))
            );
        }
        assert_eq!(expr::work_done(), after);

        c.move_point(c.id("O").unwrap(), 50.0, 50.0).unwrap();
        assert!(clip.segments(&c).is_empty());
    }

    #[test]
    fn a_long_path_clips_with_one_charged_pass() {
        let c = script::load(
            "O = (0, 0)\nk = Circle(O, 1.5)\np = PolyLine(Sequence((j, If(j < 1000, 0, 3)), j, 0, 1000))",
        ).unwrap();
        let clip = ClipDef::parse(&c, "IntersectPath", &["p", "k"]).unwrap();
        let before = expr::work_done();
        assert_eq!(
            &*clip.segments(&c),
            &[((0.0, 0.0), (1.0, 0.0)), ((1.0, 0.0), (1.5, 0.0))]
        );
        assert_eq!(expr::work_done() - before, 32 * 1001);
    }

    #[test]
    fn the_clip_command_builds_all_outputs_of_a_long_path() {
        let mut c = script::load("O = (0, 0)\nk = Circle(O, 1)").unwrap();
        let points: Vec<_> = (1..=100_000)
            .map(|j| {
                c.add(
                    &format!("A{j}"),
                    Def::FreePoint {
                        x: f64::from(j) / 100_001.0,
                        y: 0.0,
                    },
                )
                .unwrap()
            })
            .collect();
        let p = c
            .add_with_list("p", &points, |list| {
                Def::Polygon(PolygonDef::PolyLine(list))
            })
            .unwrap();
        for j in 1..=100_000 {
            c.add(&format!("q_{{{j}}}"), Def::Number(f64::from(j)))
                .unwrap();
        }
        let k = c.id("k").unwrap();
        let before = expr::work_done();
        let len = c.len();
        let first = script::exec(&mut c, "q = IntersectPath(p, k)")
            .unwrap()
            .unwrap();
        assert_eq!(c.len() - len, 99_999);
        let work = expr::work_done() - before;
        assert!(
            (32 * 100_000 + 199_999..expr::MAX_EVALUATION_WORK).contains(&work),
            "{work}"
        );
        assert_eq!(c.reads(first), vec![p, k]);
        assert_eq!(c.label(first), "q_{100001}");
        let last = c.id("q_{199999}").unwrap();
        assert!(matches!(c.value(last), Value::Segment { .. }));
        let end = *points.last().unwrap();
        assert_eq!(c.direct_dependents(end).collect::<Vec<_>>(), vec![p]);
        // Rotate the last edge around its start without changing its length.
        let x = 99_999.0 / 100_001.0;
        let dy = 100_000.0 / 100_001.0 - x;
        c.move_point(end, x, dy).unwrap();
        assert_eq!(c.value(last), segment(((x, 0.0), (x, dy))));
    }

    #[test]
    fn overlay_checks_the_work_spent_during_the_sweep() {
        let a = [(0.0, 0.0), (3.0, 0.0), (3.0, 3.0), (0.0, 3.0)];
        let b = [(1.0, 1.0), (4.0, 1.0), (4.0, 4.0), (1.0, 4.0)];
        let before = expr::work_done();
        let expected = overlay(&a, &b, ClipMode::Intersection, &IntersectionWork::new()).unwrap();
        let spent = expr::work_done() - before;
        assert_eq!(expected.len(), 1);
        assert!(spent > 64);
        let run = |budget| {
            expr::with_work_limit(budget, || {
                overlay(&a, &b, ClipMode::Intersection, &IntersectionWork::new())
            })
        };
        assert!(run(spent - 1).is_none());
        assert_eq!(run(spent).unwrap(), expected);
    }

    #[test]
    fn polygon_overlay_charges_one_solve_for_its_outputs() {
        let c = script::load(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\np = Polygon(A, B, C)\nq = Polygon(A, B, C)",
        )
        .unwrap();
        let clip = ClipDef::parse(&c, "IntersectPath", &["p", "q"]).unwrap();
        let before = expr::work_done();
        let rings = clip.rings(&c);
        assert_eq!(rings.len(), 1);
        let after = expr::work_done();
        assert!(after > before);
        assert!(clip.slot(ClipOutput::Edge, 0).compute(&c).is_some());
        assert_eq!(expr::work_done(), after);
        assert!(expr::work_done() > before);
    }

    /// The script of `geomclip-union-001`: two overlapping squares.
    fn squares() -> Construction {
        script::load(
            "A = (0, 0)\nB = (6, 0)\nC = (6, 5)\nD = (0, 5)\np = Polygon(A, B, C, D)\n\
             E = (3, 2)\nF = (8, 2)\nG = (8, 7)\nH = (3, 7)\nq = Polygon(E, F, G, H)",
        )
        .unwrap()
    }

    fn xy(c: &Construction, label: &str) -> (f64, f64) {
        c.point(c.id(label).expect(label))
            .unwrap_or_else(|| panic!("{label} is undefined"))
    }

    #[test]
    fn a_polygon_union_follows_the_reference() {
        // golden/geomclip/union.json, `geomclip-union-001` and `-002`
        let mut c = squares();
        let u = script::exec(&mut c, "u = Union(p, q)").unwrap().unwrap();
        assert_eq!((c.label(u), c.kind(u)), ("u_{1}", Kind::Polygon));
        assert_eq!(c.value(u), Value::Polygon { area: 46.0 });
        // the contour from its first vertex, in the reference's order, with
        // the default labels of the points and the edges
        let vertices: Vec<_> = c.vertices(u).collect::<Option<_>>().unwrap();
        assert_eq!(
            vertices,
            [
                (6.0, 2.0),
                (8.0, 2.0),
                (8.0, 7.0),
                (3.0, 7.0),
                (3.0, 5.0),
                (0.0, 5.0),
                (0.0, 0.0),
                (6.0, 0.0)
            ]
        );
        assert_eq!(
            ["I", "J", "K", "L", "M", "N", "O", "P"]
                .map(|l| xy(&c, l))
                .to_vec(),
            vertices
        );
        assert_eq!(
            c.value(c.id("i").unwrap()),
            segment(((6.0, 2.0), (8.0, 2.0)))
        );
        assert_eq!(
            c.value(c.id("s").unwrap()),
            segment(((6.0, 0.0), (6.0, 2.0)))
        );
        let labels: Vec<_> = c.ids().map(|id| c.label(id).to_owned()).collect();
        assert_eq!(labels.len(), c.len());
        assert!(!labels.iter().any(|l| l.starts_with('\0')));
    }

    #[test]
    fn disjoint_polygons_give_a_polygon_each() {
        // golden/geomclip/union.json, `geomclip-union-002`
        let mut c = script::load(
            "A = (0, 0)\nB = (6, 0)\nC = (6, 5)\nD = (0, 5)\np = Polygon(A, B, C, D)\n\
             E = (8, 1)\nF = (10, 1)\nG = (10, 3)\nH = (8, 3)\nq = Polygon(E, F, G, H)",
        )
        .unwrap();
        let first = script::exec(&mut c, "u = Union(p, q)").unwrap().unwrap();
        assert_eq!(c.label(first), "u_{1}");
        // each contour from its first vertex, in the reference's order
        assert_eq!(
            c.vertices(first).collect::<Option<Vec<_>>>().unwrap(),
            [(6.0, 5.0), (0.0, 5.0), (0.0, 0.0), (6.0, 0.0)]
        );
        let second = c.id("u_{2}").unwrap();
        assert_eq!(c.value(second), Value::Polygon { area: 4.0 });
        assert_eq!(
            c.vertices(second).collect::<Option<Vec<_>>>().unwrap(),
            [(10.0, 3.0), (8.0, 3.0), (8.0, 1.0), (10.0, 1.0)]
        );
        assert_eq!(xy(&c, "P"), (10.0, 1.0));
        // they move apart: both stay, with their vertices
        for (label, x, y) in [("E", 7.0, 1.0), ("F", 11.0, 1.0)] {
            c.move_point(c.id(label).unwrap(), x, y).unwrap();
        }
        assert_eq!(c.value(second), Value::Polygon { area: 6.0 });
        assert_eq!(xy(&c, "O"), (7.0, 1.0));
    }

    #[test]
    fn a_union_moves_through_the_states_of_the_reference() {
        // golden/geomclip/union.json, `geomclip-union-003`
        let mut c = squares();
        script::exec(&mut c, "u = Union(p, q)").unwrap();
        let area = |c: &Construction| match c.value(c.id("u_{1}").unwrap()) {
            Value::Polygon { area } => area,
            other => panic!("{other:?}"),
        };
        let vertices = |c: &Construction| {
            c.vertices(c.id("u_{1}").unwrap())
                .collect::<Option<Vec<_>>>()
                .unwrap()
                .len()
        };
        // the second square moves inside the first
        for (label, x, y) in [("E", 1.0, 1.0), ("F", 5.0, 1.0), ("G", 5.0, 4.0)] {
            c.move_point(c.id(label).unwrap(), x, y).unwrap();
        }
        assert_eq!((vertices(&c), area(&c)), (7, 32.0));
        c.move_point(c.id("H").unwrap(), 1.0, 4.0).unwrap();
        assert_eq!((vertices(&c), area(&c)), (4, 30.0));
        assert_eq!(c.value(c.id("M").unwrap()), Value::Undefined);
        assert_eq!(c.value(c.id("m").unwrap()), Value::Undefined);
        // and out on the other side
        c.move_point(c.id("H").unwrap(), -1.0, 4.0).unwrap();
        assert_eq!((vertices(&c), area(&c)), (7, 30.75));
        c.move_point(c.id("E").unwrap(), -2.0, 1.0).unwrap();
        assert_eq!((vertices(&c), area(&c)), (8, 34.5));
        assert_eq!(xy(&c, "M"), (-2.0, 1.0));
    }

    #[test]
    fn a_union_of_disjoint_polygons_touches_at_one_corner_and_merges() {
        // golden/geomclip/union.json, `geomclip-union-005`
        let mut c = script::load(
            "A = (0, 0)\nB = (6, 0)\nC = (6, 5)\nD = (0, 5)\np = Polygon(A, B, C, D)\n\
             E = (8, 3)\nF = (10, 3)\nG = (10, 7)\nH = (8, 7)\nq = Polygon(E, F, G, H)",
        )
        .unwrap();
        let first = script::exec(&mut c, "u = Union(p, q)").unwrap().unwrap();
        let second = c.id("u_{2}").unwrap();
        let rings = |c: &Construction, id| {
            c.vertices(id)
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default()
        };
        assert_eq!(
            rings(&c, first),
            [(10.0, 7.0), (8.0, 7.0), (8.0, 3.0), (10.0, 3.0)]
        );
        assert_eq!(
            rings(&c, second),
            [(6.0, 5.0), (0.0, 5.0), (0.0, 0.0), (6.0, 0.0)]
        );
        // the second square meets the first at its corner only: two polygons
        // that share the vertex
        c.move_point(c.id("E").unwrap(), 6.0, 5.0).unwrap();
        assert_eq!(c.value(first), Value::Polygon { area: 10.0 });
        assert_eq!(
            rings(&c, first),
            [(10.0, 7.0), (8.0, 7.0), (6.0, 5.0), (10.0, 3.0)]
        );
        assert_eq!((xy(&c, "K"), xy(&c, "M")), ((6.0, 5.0), (6.0, 5.0)));
        assert_eq!(c.value(second), Value::Polygon { area: 30.0 });
        // overlapping: one polygon with eight vertices, the second undefined
        c.move_point(c.id("E").unwrap(), 2.0, 2.0).unwrap();
        assert_eq!(
            c.value(first),
            Value::Polygon {
                area: 45.400_000_000_000_006
            }
        );
        assert_eq!(
            rings(&c, first),
            [
                (6.0, 2.5),
                (10.0, 3.0),
                (10.0, 7.0),
                (8.0, 7.0),
                (5.6, 5.0),
                (0.0, 5.0),
                (0.0, 0.0),
                (6.0, 0.0)
            ]
        );
        assert_eq!(c.value(second), Value::Undefined);
        assert_eq!(xy(&c, "M"), (5.6, 5.0));
        // back to the corner, then apart
        c.move_point(c.id("E").unwrap(), 6.0, 5.0).unwrap();
        assert_eq!(c.value(second), Value::Polygon { area: 30.0 });
        c.move_point(c.id("G").unwrap(), 11.0, 9.0).unwrap();
        assert_eq!(c.value(first), Value::Polygon { area: 14.0 });
        c.move_point(c.id("E").unwrap(), 9.0, 4.0).unwrap();
        assert_eq!(c.value(first), Value::Polygon { area: 9.0 });
        assert_eq!(xy(&c, "K"), (9.0, 4.0));
    }

    #[test]
    fn a_union_with_a_hole_keeps_two_contours() {
        // golden/geomclip/union.json, `geomclip-union-006`
        let mut c = script::load(
            "A = (0, 0)\nB = (6, 0)\nC = (6, 2)\nD = (2, 2)\nE = (2, 4)\nF = (6, 4)\nG = (6, 6)\nH = (0, 6)\n\
             p = Polygon(A, B, C, D, E, F, G, H)\n\
             I = (4, -1)\nJ = (5, -1)\nK = (5, 7)\nL = (4, 7)\nq = Polygon(I, J, K, L)\nu = Union(p, q)",
        )
        .unwrap();
        let outer = c.id("u_{1}").unwrap();
        let hole = c.id("u_{2}").unwrap();
        assert_eq!(c.value(outer), Value::Polygon { area: 36.0 });
        // a hole runs clockwise, so its signed area is negative
        assert_eq!(c.value(hole), Value::Polygon { area: -4.0 });
        // the hole runs clockwise, from its first vertex in the reference
        assert_eq!(
            c.vertices(hole).collect::<Option<Vec<_>>>().unwrap(),
            [(4.0, 2.0), (2.0, 2.0), (2.0, 4.0), (4.0, 4.0)]
        );
        assert_eq!(
            c.vertices(outer).collect::<Option<Vec<_>>>().unwrap().len(),
            16
        );
        // the bar widens: the hole shrinks, then the outer contour simplifies
        for (label, x) in [("I", 3.0), ("L", 3.0)] {
            let (_, y) = xy(&c, label);
            c.move_point(c.id(label).unwrap(), x, y).unwrap();
        }
        assert_eq!(
            c.vertices(hole).collect::<Option<Vec<_>>>().unwrap(),
            [(3.0, 2.0), (2.0, 2.0), (2.0, 4.0), (3.0, 4.0)]
        );
        assert_eq!(c.value(hole), Value::Polygon { area: -2.0 });
        for (label, x) in [("J", 6.0), ("K", 6.0)] {
            let (_, y) = xy(&c, label);
            c.move_point(c.id(label).unwrap(), x, y).unwrap();
        }
        assert_eq!(c.value(outer), Value::Polygon { area: 42.0 });
        assert_eq!(
            c.vertices(outer).collect::<Option<Vec<_>>>().unwrap(),
            [
                (3.0, 7.0),
                (3.0, 6.0),
                (0.0, 6.0),
                (0.0, 0.0),
                (3.0, 0.0),
                (3.0, -1.0),
                (6.0, -1.0),
                (6.0, 7.0)
            ]
        );
        // the bar fills the notch: no hole
        for (label, x) in [("I", 2.0), ("L", 2.0)] {
            let (_, y) = xy(&c, label);
            c.move_point(c.id(label).unwrap(), x, y).unwrap();
        }
        assert_eq!(c.value(hole), Value::Undefined);
        assert_eq!(c.value(outer), Value::Polygon { area: 44.0 });
    }

    #[test]
    fn an_undefined_input_gives_an_undefined_union() {
        // The reference loops forever in `Edge.findNextLocMin` here
        // (DIFFERENCES.md), so no golden case shows it.
        let mut c = script::load(
            "g: x = 0\nh: x = 1\nE = Intersect(g, h)\nF = (1, 1)\nG = (5, 1)\nq = Polygon(E, F, G)",
        )
        .unwrap();
        assert_eq!(c.value(c.id("q").unwrap()), Value::Undefined);
        let u = script::exec(&mut c, "u = Union(q, Polygon((0, 0), (6, 0), (0, 5)))")
            .unwrap()
            .unwrap();
        assert_eq!(c.label(u), "u_{1}");
        assert_eq!(c.value(u), Value::Undefined);
        let point = c.id("A").unwrap();
        assert_eq!(c.value(point), Value::Undefined);
        assert_eq!(c.reads(u).len(), 2);
    }

    #[test]
    fn the_union_of_two_lists_is_unchanged() {
        // `CommandsTest.cmdUnion`, next to a polygon union
        let mut c = squares();
        script::exec(&mut c, "l = {1, 2, 3}").unwrap();
        script::exec(&mut c, "k = {2, 2, 2, 4, 4, 4}").unwrap();
        let list = script::exec(&mut c, "w = Union(l, k)").unwrap().unwrap();
        assert_eq!(c.kind(list), Kind::List);
        assert_eq!(c.label(list), "w");
        let elements: Vec<f64> = c
            .elements(list)
            .unwrap()
            .iter()
            .map(|element| match element {
                crate::expr::Element::Value(_, Value::Number(v)) => v,
                _ => panic!("not a number"),
            })
            .collect();
        assert_eq!(elements, [1.0, 2.0, 3.0, 4.0]);
        let before = c.len();
        let polygon = script::exec(&mut c, "u = Union(p, q)").unwrap().unwrap();
        assert_eq!(c.label(polygon), "u_{1}");
        // the list takes no default label away from the polygon's outputs
        assert_eq!(c.label(c.id("I").unwrap()), "I");
        assert_eq!(c.label(c.id("i").unwrap()), "i");
        assert_eq!(c.len() - before, 17);
    }

    #[test]
    fn union_refuses_what_it_does_not_take() {
        let mut c = squares();
        for (line, error) in [
            ("w = Union(p)", "`Union` does not take 1 argument(s)"),
            ("w = Union(p, q, q)", "`Union` does not take 3 argument(s)"),
            ("w = Union(A, B)", "`A` is a point, expected a polygon"),
            ("w = Union(p, A)", "`A` is a point, expected a polygon"),
            // the list literal is evaluated first (`resArgs`), then refused
            (
                "w = Union(p, {1, 2})",
                "`{1, 2}` is a list, expected a polygon",
            ),
            // the union of a list keeps the message of the list commands
            (
                "w = Union({1, 2}, p)",
                "`Union` of a list does not take 2 arguments",
            ),
        ] {
            let before = c.len();
            assert_eq!(
                script::exec(&mut c, line).map(|_| ()),
                Err(error.to_owned()),
                "{line}"
            );
            assert_eq!(c.len(), before, "{line} leaves nothing behind");
        }
    }

    #[test]
    fn polygons_built_inside_the_union_command() {
        // `CommandsTest.cmdUnion`, `join = Union[Polygon[...], Polygon[...]]`
        let mut c = Construction::new();
        let first = script::exec(
            &mut c,
            "join = Union(Polygon((1, 1), (1, 0), (0, 1)), Polygon((0, 0), (1, 0), (0, 1)))",
        )
        .unwrap()
        .unwrap();
        assert_eq!(c.label(first), "join_{1}");
        assert_eq!(c.value(first), Value::Polygon { area: 1.0 });
        assert_eq!(
            c.vertices(first).collect::<Option<Vec<_>>>().unwrap(),
            [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
        );
        // the nested polygons and their points stay unlabelled, so the
        // outputs take the default labels the reference gives them
        assert_eq!(
            ["A", "B", "C", "D"].map(|l| xy(&c, l)),
            [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
        );
        for (label, length) in [("f", 1.0), ("g", 1.0), ("h", 1.0), ("i", 1.0)] {
            let Value::Segment { x1, y1, x2, y2 } = c.value(c.id(label).unwrap()) else {
                panic!("{label} is no segment");
            };
            assert!(((x2 - x1).hypot(y2 - y1) - length).abs() < 1e-12);
        }
        let visible = c.ids().filter(|&id| !c.label(id).starts_with('\0')).count();
        assert_eq!(visible, 9);
    }

    #[test]
    fn a_saved_union_names_its_outputs() {
        use crate::script::{exec, multi_output_count};
        let mut c = squares();
        script::exec(&mut c, "u = Union(p, q)").unwrap();
        let first = exec(
            &mut c,
            "{poly_{1}, T, U, V, W, Z, A_1, B_1, C_1, t, v, w, aa_1, bb_1, cc_1, dd_1, ee_1} = \
             Union(p, q)",
        )
        .unwrap()
        .unwrap();
        assert_eq!(c.label(first), "poly_{1}");
        assert_eq!(xy(&c, "T"), (6.0, 2.0));
        assert_eq!(xy(&c, "C_1"), (6.0, 0.0));
        assert_eq!(
            c.value(c.id("ee_1").unwrap()),
            segment(((6.0, 0.0), (6.0, 2.0)))
        );
        assert_eq!(
            multi_output_count(&c, "Union(p, q)"),
            Some(Ok(17)),
            "the union of lists is not a clip of polygons"
        );
        assert_eq!(multi_output_count(&c, "Union({1, 2}, {3})"), None);
        assert_eq!(multi_output_count(&c, "Difference(p, q)"), Some(Ok(13)));
        // too few slots: nothing changes
        let before = c.len();
        assert_eq!(
            exec(&mut c, "{a_1, a_2} = Union(p, q)"),
            Err("the command creates 17 outputs, but 2 labels are given".into())
        );
        assert_eq!(c.len(), before);
    }

    #[test]
    fn a_saved_union_keeps_the_outputs_a_file_names() {
        use crate::script::{exec, saved_clip};
        // a file saved while the second square was inside the first names
        // the eight points and edges the union had when it was created
        let mut c = script::load(
            "A = (0, 0)\nB = (6, 0)\nC = (6, 5)\nD = (0, 5)\np = Polygon(A, B, C, D)\n\
             E = (2, 1)\nF = (4, 1)\nG = (4, 3)\nH = (2, 3)\nq = Polygon(E, F, G, H)",
        )
        .unwrap();
        let first = exec(
            &mut c,
            "{ff_{1}, D_1, E_1, F_1, G_1, H_1, I_1, J_1, K_1, pp_1, qq_1, rr_1, ss_1, tt_1, \
             uu_1, vv_1, ww_1} = $clip(Union(p, q), 1, 8, 8)",
        )
        .unwrap()
        .unwrap();
        assert_eq!(c.label(first), "ff_{1}");
        assert_eq!(c.value(first), Value::Polygon { area: 30.0 });
        assert_eq!(xy(&c, "D_1"), (6.0, 5.0));
        assert_eq!(xy(&c, "G_1"), (6.0, 0.0));
        assert_eq!(c.value(c.id("H_1").unwrap()), Value::Undefined);
        assert_eq!(c.value(c.id("ww_1").unwrap()), Value::Undefined);
        // the slots fill as the union grows
        c.move_point(c.id("F").unwrap(), 8.0, 1.0).unwrap();
        assert_eq!(xy(&c, "D_1"), (6.0, 1.0));
        assert_eq!(xy(&c, "I_1"), (0.0, 0.0));
        assert_eq!(xy(&c, "J_1"), (6.0, 0.0));
        assert_eq!(c.value(c.id("K_1").unwrap()), Value::Undefined);
        assert_eq!(
            c.value(c.id("vv_1").unwrap()),
            segment(((6.0, 0.0), (6.0, 1.0)))
        );
        // the eighth edge has no vertices yet
        assert_eq!(c.value(c.id("ww_1").unwrap()), Value::Undefined);
        assert_eq!(
            saved_clip("$clip(Union(p, q), 1, 7, 7)"),
            Some(("Union(p, q)", [1, 7, 7]))
        );
        assert_eq!(saved_clip("Union(p, q)"), None);
        assert_eq!(saved_clip("$clip(Union(p, q), 1, 7)"), None);
        // a command of four arguments with numbers is no saved clip
        assert_eq!(saved_clip("Element(l, 1, 2, 3)"), None);
        assert_eq!(saved_clip("$saved(l, 1, 2, 3)"), None);
        assert_eq!(saved_clip("$clip(Union(p, q), 1, x, 7)"), None);
        // sizes that the labels cannot hold are refused before any output
        // is made, and a clip always has a polygon
        let before = c.len();
        for sizes in [
            "18446744073709551615, 1, 1",
            "1, 99999999999, 0",
            "1, 1, 1",
            "0, 1, 1",
        ] {
            assert_eq!(
                exec(
                    &mut c,
                    &format!("{{xx_1, yy_1}} = $clip(Union(p, q), {sizes})")
                ),
                Err(
                    "`$clip` needs a polygon and a label for each output, but 2 labels are given"
                        .into()
                ),
                "{sizes}"
            );
            assert_eq!(c.len(), before);
        }
        // a saved form of anything else is refused
        script::exec(&mut c, "l = {1, 2}").unwrap();
        script::exec(&mut c, "k = {3}").unwrap();
        assert_eq!(
            exec(&mut c, "{dd_1} = $clip(Union(l, k), 1, 7, 7)"),
            Err("`$clip` needs a clip of two polygons, got `Union(l, k)`".into())
        );
    }
}
