//! Native command definitions for geometry with labelled inputs.

use super::{failure, number, ExportError, Writer};
use geo_kernel::algo::{
    arc::ArcDef,
    conic::ConicDef,
    general_conic::GeneralConicDef,
    lines::LineDef,
    measure::MeasureDef,
    path::PathDef,
    polygon::{Count, PolygonDef},
    transform::TransformDef,
    vector::VectorDef,
};
use geo_kernel::{script, Def, Id, Kind, LocusDef};

pub(super) fn is_rigid_vertex(def: Def) -> bool {
    matches!(
        def,
        Def::Path(PathDef::RigidEndpoint { .. })
            | Def::Polygon(
                PolygonDef::RigidFrameVertex { .. } | PolygonDef::RigidDegenerateVertex { .. }
            )
    )
}

impl Writer<'_> {
    /// The reference saves the replacement point's own definition.
    pub(super) fn live_rigid_vertex(&mut self, id: Id, def: Def) -> Result<(), ExportError> {
        let c = self.c;
        match def {
            Def::Path(PathDef::RigidEndpoint { anchor, radius, .. }) => {
                let circle = format!("Circle[{}, {}]", c.label(anchor), number(radius));
                self.command("Point", &[&circle], &[id])?;
            }
            Def::Polygon(PolygonDef::RigidFrameVertex {
                anchor,
                pivot,
                along,
                across,
            }) => {
                let (anchor, pivot) = (c.label(anchor), c.label(pivot));
                let dx = format!("(x({pivot}) - x({anchor}))");
                let dy = format!("(y({pivot}) - y({anchor}))");
                let length = format!("sqrt({dx}^2 + {dy}^2)");
                let (along, across) = (number(along), number(across));
                let x = format!("x({anchor}) + (({along}) * {dx} - ({across}) * {dy}) / {length}");
                let y = format!("y({anchor}) + (({along}) * {dy} + ({across}) * {dx}) / {length}");
                self.expression(id, &format!("({x}, {y})"))?;
            }
            Def::Polygon(PolygonDef::RigidDegenerateVertex { anchor, pivot }) => {
                let (anchor, pivot) = (c.label(anchor), c.label(pivot));
                let exp = format!(
                    "((x({pivot}) - x({anchor})) * (0 / 0), (y({pivot}) - y({anchor})) * (0 / 0))"
                );
                self.expression(id, &exp)?;
            }
            _ => unreachable!("a replacement rigid vertex"),
        }
        Ok(())
    }

    /// Once the replacement points have their own definitions, the file
    /// makes an ordinary polygon. Its unlabelled sides occupy empty slots.
    pub(super) fn live_replacement_polygon(
        &mut self,
        points: &[Id],
        outputs: &[Id],
    ) -> Result<bool, ExportError> {
        let c = self.c;
        if points.iter().any(|&id| c.label(id).starts_with('\0')) {
            return Ok(false);
        }
        let Some((&polygon, sides)) = outputs.split_first() else {
            return Ok(false);
        };
        let mut sides = sides.iter().copied().peekable();
        let mut slots = vec![c.label(polygon)];
        for (i, &start) in points.iter().enumerate() {
            let end = points[(i + 1) % points.len()];
            let label = if sides
                .peek()
                .is_some_and(|&id| c.def(id) == Def::Segment(start, end))
            {
                c.label(sides.next().expect("checked side"))
            } else {
                ""
            };
            slots.push(label);
        }
        if sides.next().is_some() {
            return Ok(false);
        }
        self.xml.open("command", &[("name", "Polygon")])?;
        self.xml.numbered(
            "input",
            points.iter().map(|&id| c.label(id)).collect::<Vec<_>>(),
        )?;
        self.xml.numbered("output", slots)?;
        self.xml.buffer.push_str("</command>\n");
        Ok(true)
    }

    pub(super) fn live_definition(
        &mut self,
        def: Def,
        outputs: &[Id],
    ) -> Result<bool, ExportError> {
        use Def::*;
        let c = self.c;
        let mut command = |name, ids: &[Id]| self.live_command(name, ids, outputs);
        match def {
            Line(a, b) => command("Line", &[a, b]),
            Segment(a, b) if outputs.len() == 1 => command("Segment", &[a, b]),
            Midpoint(a, b) => command("Midpoint", &[a, b]),
            Distance(a, b) => command("Distance", &[a, b]),
            IntersectLines(a, b) => command("Intersect", &[a, b]),
            Parallel { through, to } => command("Line", &[through, to]),
            Perpendicular { through, to } => command("OrthogonalLine", &[through, to]),
            CircleThrough { center, through } => command("Circle", &[center, through]),
            CircleRadius { center, radius } => command("Circle", &[center, radius]),
            Lines(LineDef::BisectorPoints(a, b)) => command("LineBisector", &[a, b]),
            Lines(LineDef::BisectorSegment(s)) => command("LineBisector", &[s]),
            Lines(LineDef::Fit { points, x_on_y }) => {
                command(if x_on_y { "FitLineX" } else { "FitLineY" }, &[points])
            }
            Lines(LineDef::AngleBisectorPoints { leg1, vertex, leg2 }) => {
                command("AngularBisector", &[leg1, vertex, leg2])
            }
            Conic(ConicDef::ThroughThree(a, b, d)) => command("Circle", &[a, b, d]),
            Conic(ConicDef::SegmentRadius { center, segment }) => {
                command("Circle", &[center, segment])
            }
            Conic(ConicDef::LiteralRadius { center, radius })
                if !c.label(center).starts_with('\0') =>
            {
                self.command("Circle", &[c.label(center), &number(radius)], outputs)?;
                Ok(true)
            }
            Conic(ConicDef::Incircle(a, b, d)) => command("Incircle", &[a, b, d]),
            Conic(ConicDef::Center(shape)) => command("Center", &[shape]),
            Conic(ConicDef::MidpointSegment(s)) => command("Midpoint", &[s]),
            Vector(VectorDef::Between(a, b)) => command("Vector", &[a, b]),
            Vector(VectorDef::Position(a)) => command("Vector", &[a]),
            Vector(VectorDef::RayPoints(a, b) | VectorDef::RayVector(a, b)) => {
                command("Ray", &[a, b])
            }
            Vector(VectorDef::LineVector(a, b)) => command("Line", &[a, b]),
            Vector(VectorDef::OrthoLineVector(a, b)) => command("OrthogonalLine", &[a, b]),
            Vector(VectorDef::Translate { src, by, .. }) => command("Translate", &[src, by]),
            Vector(VectorDef::TranslateTo { vector, start }) => {
                command("Translate", &[vector, start])
            }
            Vector(VectorDef::Length(v)) => command("Length", &[v]),
            Transform(TransformDef::MirrorPoint { src, center, .. }) => {
                command("Mirror", &[src, center])
            }
            Transform(TransformDef::MirrorLine { src, mirror, .. }) => {
                command("Mirror", &[src, mirror])
            }
            Transform(TransformDef::Invert { src, circle, .. }) => {
                command("Mirror", &[src, circle])
            }
            Transform(TransformDef::Rotate {
                src, angle, center, ..
            }) => match center {
                Some(center) => command("Rotate", &[src, angle, center]),
                None => command("Rotate", &[src, angle]),
            },
            Transform(TransformDef::Dilate {
                src,
                factor,
                center,
                ..
            }) => match center {
                Some(center) => command("Dilate", &[src, factor, center]),
                None => command("Dilate", &[src, factor]),
            },
            Measure(MeasureDef::Length(id)) => command("Length", &[id]),
            Measure(MeasureDef::Radius(id)) => command("Radius", &[id]),
            Measure(MeasureDef::CircleArea(id)) => command("Area", &[id]),
            Measure(MeasureDef::Slope(id)) => command("Slope", &[id]),
            // AlgoDistanceLineLine writes its inputs in reverse order.
            Measure(MeasureDef::DistanceLines(first, second)) => {
                command("Distance", &[second, first])
            }
            Measure(MeasureDef::DistancePointPath { point, path }) => {
                command("Distance", &[point, path])
            }
            Polygon(PolygonDef::Polygon(ids)) => command("Polygon", c.list(ids)),
            Polygon(PolygonDef::PolyLine(ids)) => command("PolyLine", c.list(ids)),
            Polygon(PolygonDef::Area(p)) => command("Area", &[p]),
            Polygon(PolygonDef::Perimeter(p)) => command("Perimeter", &[p]),
            Polygon(PolygonDef::Centroid(p)) => command("Centroid", &[p]),
            GeneralConic(GeneralConicDef::FivePoints(ids)) => command("Conic", c.list(ids)),
            GeneralConic(GeneralConicDef::FociPoint {
                f1,
                f2,
                through,
                hyperbola,
            }) => command(
                if hyperbola { "Hyperbola" } else { "Ellipse" },
                &[f1, f2, through],
            ),
            GeneralConic(GeneralConicDef::Parabola { focus, directrix }) => {
                command("Parabola", &[focus, directrix])
            }
            Path(PathDef::On { path }) => command("Point", &[path]),
            Path(PathDef::OnParam { path, param }) => command("Point", &[path, param]),
            Path(PathDef::InRegion { region }) => command("PointIn", &[region]),
            Path(PathDef::Parameter { point }) => command("PathParameter", &[point]),
            Arc(ArcDef::Circle {
                center,
                start,
                end,
                sector,
            }) => command(
                if sector { "CircleSector" } else { "CircleArc" },
                &[center, start, end],
            ),
            Arc(ArcDef::Circum { a, b, c, sector }) => command(
                if sector {
                    "CircumcircleSector"
                } else {
                    "CircumcircleArc"
                },
                &[a, b, c],
            ),
            Arc(ArcDef::Semicircle { a, b }) => command("Semicircle", &[a, b]),
            Locus(LocusDef::Path { point, mover }) => command("Locus", &[point, mover]),
            Locus(LocusDef::Slider { point, slider }) => command("Locus", &[point, slider]),
            _ => Ok(false),
        }
    }

    /// GeoGebra saves Segment(point, length) as a path point on an
    /// anonymous circle followed by an ordinary two-point segment.
    pub(super) fn live_fixed_segment(
        &mut self,
        outputs: &[Id],
        source: &str,
    ) -> Result<bool, ExportError> {
        let [endpoint, segment] = *outputs else {
            return Ok(false);
        };
        let c = self.c;
        // `RigidPolygon` gives the endpoint of a side a circle of its own.
        if let Def::Path(PathDef::RigidEndpoint { anchor, .. }) = c.def(endpoint) {
            let points = [anchor, endpoint];
            if c.def(segment) != Def::Segment(anchor, endpoint)
                || points.iter().any(|&id| c.label(id).starts_with('\0'))
            {
                return Ok(false);
            }
            self.live_rigid_vertex(endpoint, c.def(endpoint))?;
            self.element(endpoint, source, false)?;
            self.command("Segment", &points.map(|id| c.label(id)), &[segment])?;
            self.element(segment, source, false)?;
            return Ok(true);
        }
        let Def::Path(PathDef::FixedEndpoint { start, length }) = c.def(endpoint) else {
            return Ok(false);
        };
        if c.def(segment) != Def::Segment(start, endpoint) {
            return Ok(false);
        }
        let inline = if c.label(start).starts_with('\0')
            || matches!(length, Count::Object(id) if c.label(id).starts_with('\0'))
        {
            let rhs = c.construction_source(segment).or_else(|| {
                script::split_comment(source)
                    .0
                    .split_once('=')
                    .map(|(_, rhs)| rhs.trim())
            });
            match rhs.and_then(script::split_call) {
                Some(("Segment", args)) if args.len() == 2 => Some([args[0], args[1]]),
                _ => return Err(failure("missing inline fixed-segment definition")),
            }
        } else {
            None
        };
        let literal;
        let length = match length {
            Count::Literal(length) => {
                literal = number(length);
                &literal
            }
            Count::Object(id) if c.label(id).starts_with('\0') => {
                super::syntax(inline.expect("an inline argument")[1])?
            }
            Count::Object(id) => super::syntax(c.label(id))?,
        };
        let start = super::syntax(if c.label(start).starts_with('\0') {
            inline.expect("an inline argument")[0]
        } else {
            c.label(start)
        })?;
        if start
            .len()
            .saturating_add(length.len())
            .saturating_add("Circle[, ]".len())
            > crate::xml::MAX_ATTRIBUTE_BYTES
        {
            return Err(failure(
                "fixed segment circle exceeds the import attribute size limit",
            ));
        }
        let circle = format!("Circle[{start}, {length}]");
        self.command("Point", &[&circle], &[endpoint])?;
        self.element(endpoint, source, false)?;
        self.command("Segment", &[start, c.label(endpoint)], &[segment])?;
        self.element(segment, source, false)?;
        Ok(true)
    }

    /// `CmdSlowPlot` leaves a slider, two corners of the view without a name
    /// and a function up to the place that the slider tells.
    pub(super) fn slow_plot(&mut self, outputs: &[Id], line: &str) -> Result<bool, ExportError> {
        let c = self.c;
        let definition = script::split_comment(line).0.split_once(['=', ':']);
        let call = definition.and_then(|(_, rhs)| script::split_call(rhs.trim()));
        let (Some(("SlowPlot", args)), [slider, plot]) = (call, outputs) else {
            return Ok(false);
        };
        let drawn = |id: &Id| matches!(c.kind(*id), Kind::Function | Kind::Line);
        let drawn = c.reads(*plot).into_iter().find(drawn);
        let drawn = drawn.ok_or_else(|| failure("a slow plot without its function"))?;
        self.element(*slider, line, true)?;
        for corner in ["1", "2"] {
            self.xml.open("command", &[("name", "Corner")])?;
            self.xml.numbered("input", [corner])?;
            self.xml.numbered("output", [""])?;
            self.xml.buffer.push_str("</command>\n");
        }
        let (slider, name) = (c.label(*slider), c.label(drawn));
        let plot = *plot;
        let end = format!("(x(Corner(2) - Corner(1)) * {slider}) + x(Corner(1))");
        let body = if !name.starts_with('\0') {
            format!("If(x < {end}, {name}(x))")
        } else if c.kind(drawn) == Kind::Function {
            format!("If(x < {end}, {})", super::syntax(args[0])?)
        } else {
            // The reference writes `Line[A, B](x)`, which it cannot read: its
            // function is undefined when the file is opened.
            "?".to_owned()
        };
        self.expression(plot, &format!("{}(x) = {body}", c.label(plot)))?;
        self.element(plot, line, false)?;
        Ok(true)
    }

    fn live_command(
        &mut self,
        name: &str,
        inputs: &[Id],
        outputs: &[Id],
    ) -> Result<bool, ExportError> {
        if inputs.len() > crate::xml::MAX_ARGUMENTS {
            return Err(failure("command exceeds the import argument limit"));
        }
        let labels: Vec<_> = inputs.iter().map(|&id| self.c.label(id)).collect();
        if labels.iter().any(|label| label.starts_with('\0')) {
            return Ok(false);
        }
        self.command(name, &labels, outputs)?;
        Ok(true)
    }
}
