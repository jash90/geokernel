use super::{failure, number, ExportError, Writer};
use geo_kernel::algo::conic_nd::ConicType;
use geo_kernel::expr::{Element, List};
use geo_kernel::{script, ArcData, Id, Kind, LocusData, LocusPoint};
use std::f64::consts::TAU;

impl Writer<'_> {
    pub(super) fn frozen_definition(&mut self, id: Id, source: &str) -> Result<(), ExportError> {
        let c = self.c;
        let native = match c.kind(id) {
            Kind::Arc | Kind::Sector => arc(&c.arc(id).ok_or_else(missing_copy)?),
            Kind::Locus => self.locus_copy(c.locus(id).ok_or_else(missing_copy)?)?,
            Kind::List => self.frozen_list(c.elements(id).ok_or_else(missing_copy)?, source, 0)?,
            _ => return Err(missing_copy()),
        };
        self.expression(id, &native)
    }

    fn frozen_list(
        &mut self,
        list: List<'_>,
        source: &str,
        depth: usize,
    ) -> Result<String, ExportError> {
        let fields = script::split_list_literal(source)
            .filter(|fields| fields.len() == list.len() && depth < 256)
            .ok_or_else(missing_copy)?;
        let mut native = Vec::with_capacity(fields.len());
        for (index, field) in fields.into_iter().enumerate() {
            let item = if field.starts_with("$frozenArc(") {
                arc(&list.part_at(self.c, index).ok_or_else(missing_copy)?)
            } else if field.starts_with("$frozenLocus(") {
                let locus = list
                    .object_at(index)
                    .and_then(|id| self.c.locus(id))
                    .ok_or_else(missing_copy)?;
                self.locus_copy(locus)?
            } else if script::has_frozen_copy(field) {
                let Some(Element::List(nested)) = list.get(index) else {
                    return Err(missing_copy());
                };
                self.frozen_list(nested, field, depth + 1)?
            } else {
                list_item(field)
            };
            native.push(item);
        }
        Ok(format!("{{{}}}", native.join(", ")))
    }

    fn locus_copy(&mut self, locus: &LocusData) -> Result<String, ExportError> {
        if !locus.defined {
            return Ok("CopyFreeObject(ConvexHull({}))".into());
        }
        let points = locus.points.as_slice();
        let finite = |sample: &LocusPoint| sample.x.is_finite() && sample.y.is_finite();
        if points.iter().all(finite) && points.iter().skip(1).all(|p| p.line_to) {
            return self.locus_chain(points);
        }
        self.locus_pieces(points)
    }

    fn locus_chain(&mut self, points: &[LocusPoint]) -> Result<String, ExportError> {
        if points.is_empty() {
            return Ok("CopyFreeObject(ShortestDistance({Segment((0,0),(1,0)),Segment((2,0),(3,0))},(0,0),(3,0),false))".into());
        }
        // ShortestDistance keys the graph by point identity. Distinct labels
        // retain repeated vertices, including the last vertex of a closed path.
        let labels = points
            .iter()
            .map(|p| self.export_expression_helper("point", &point(p.x, p.y)))
            .collect::<Result<Vec<_>, _>>()?;
        let first = &labels[0];
        let last = labels.last().expect("nonempty path");
        let segments = if labels.len() == 1 {
            format!("Segment({first},{first})")
        } else {
            labels
                .windows(2)
                .map(|ends| format!("Segment({},{})", ends[0], ends[1]))
                .collect::<Vec<_>>()
                .join(",")
        };
        Ok(format!(
            "CopyFreeObject(ShortestDistance({{{segments}}},{first},{last},false))"
        ))
    }

    fn locus_pieces(&mut self, points: &[LocusPoint]) -> Result<String, ExportError> {
        // GeoLocus has no saved point array. A list of paths lets Locus
        // sample each connected piece without joining across its breaks.
        let mut pieces: Vec<Vec<String>> = Vec::new();
        let mut connect = false;
        for p in points {
            if !p.x.is_finite() || !p.y.is_finite() {
                connect = false;
                continue;
            }
            if !connect || !p.line_to {
                pieces.push(Vec::new());
            }
            pieces
                .last_mut()
                .expect("piece started")
                .push(point(p.x, p.y));
            connect = true;
        }
        let mut paths = Vec::with_capacity(pieces.len());
        for mut piece in pieces {
            if piece.len() == 1 {
                piece.push(piece[0].clone());
            }
            paths.push(format!("PolyLine({{{}}})", piece.join(",")));
        }
        if paths.is_empty() {
            return self.locus_chain(&[]);
        }
        let path = self.export_expression_helper("list", &format!("{{{}}}", paths.join(",")))?;
        let p = self.export_expression_helper("point", &format!("Point({path},0)"))?;
        let q = self.export_expression_helper("point", &format!("(x({p}),y({p}))"))?;
        Ok(format!("CopyFreeObject(Locus({q},{p}))"))
    }
}

fn missing_copy() -> ExportError {
    failure("a frozen copy no longer matches its saved value")
}

fn list_item(source: &str) -> String {
    match script::split_call(source) {
        Some(("Conic", args)) if args.len() == 6 => format!("Conic({{{}}})", args.join(",")),
        Some(("$point", args)) => format!("({})", args.join(",")),
        Some(("$vector", args)) => format!("Vector(({}))", args.join(",")),
        _ => source.into(),
    }
}

fn arc(part: &ArcData) -> String {
    let command = if part.sector { "Sector" } else { "Arc" };
    let circular = if part.sector {
        "CircumcircleSector"
    } else {
        "CircumcircleArc"
    };
    let [x, y] = part.conic.midpoint;
    let native = if !part.defined {
        format!("{command}(Circle((0,0),1),?,?)")
    } else if let Some([(ax, ay), (bx, by)]) = part.segment() {
        let t = if part.positive { 0.5 } else { -1.0 };
        let middle = point(ax + t * (bx - ax), ay + t * (by - ay));
        format!("{circular}({},{middle},{})", point(ax, ay), point(bx, by))
    } else if part.conic.ty == ConicType::SinglePoint {
        let p = point(x, y);
        format!("{circular}({p},{p},{p})")
    } else {
        curved_part(part, command)
    };
    format!("CopyFreeObject({native})")
}

fn curved_part(part: &ArcData, command: &str) -> String {
    let [x, y] = part.conic.midpoint;
    let [a, b] = part.conic.half_axes;
    let [[ux, uy], [vx, vy]] = part.conic.eigenvec;
    let angle = |t: f64| t.rem_euclid(TAU);
    let extent = part.extent;
    if extent == TAU {
        // Applying a matrix projects both endpoints and turns a full turn
        // into a zero-length interval when the endpoints are equal.
        let [a, b, d, h, u, v] = part.conic.matrix;
        return format!(
            "{command}(Conic({{{}}}),0,{})",
            [a, b, d, 2.0 * h, 2.0 * u, 2.0 * v].map(number).join(","),
            number(TAU)
        );
    }
    let end = part.start + extent;
    let (start, end, sign) = if part.positive {
        (part.start, end, 1.0)
    } else {
        (-end, -part.start, -1.0)
    };
    let (start, end) = (angle(start), angle(end));
    let matrix = format!(
        "{{{{{},{}}},{{{},{}}}}}",
        number(a * ux),
        number(sign * b * vx),
        number(a * uy),
        number(sign * b * vy)
    );
    format!(
        "Translate(ApplyMatrix({matrix},{command}(Circle((0,0),1),{},{})),Vector({}))",
        number(start),
        number(end),
        point(x, y),
    )
}

fn point(x: f64, y: f64) -> String {
    format!("({},{})", number(x), number(y))
}
