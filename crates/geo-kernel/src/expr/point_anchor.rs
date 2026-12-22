//! A saved start point may apply a geometry command to anonymous objects.
//! Resolve just those arguments in a small private construction. The names
//! of the document are resolved against its current objects, and
//! no temporary label can escape into its dependencies.

use super::{
    anchor_argument, argument_is_vector, eval, reads_list, with_evaluation_budget, Construction,
    Def, Entry, Id, Kind, Raw, Ty, Value, VectorDef, MAX_PRESENTATION_WORK,
};
use crate::script::{parse_def, split_call};

const MAX_DEPTH: usize = 16;
const MAX_OBJECTS: usize = 64;

pub(super) fn nested(c: &Construction, text: &str, evaluate: bool) -> Option<(Vec<Id>, Value)> {
    if text.len() > MAX_PRESENTATION_WORK as usize || !text.ends_with(')') {
        return None;
    }
    with_evaluation_budget(MAX_PRESENTATION_WORK, || {
        let mut anchor = Anchor {
            source: c,
            local: Construction::new(),
            inputs: Vec::new(),
            points: Vec::new(),
            evaluate,
        };
        let id = anchor.command(text, 0)?;
        (anchor.local.kind(id) == Kind::Point).then(|| (anchor.inputs, anchor.local.value(id)))
    })
}

struct Anchor<'a> {
    source: &'a Construction,
    local: Construction,
    inputs: Vec<Id>,
    points: Vec<(Id, Id)>,
    evaluate: bool,
}

impl Anchor<'_> {
    fn next_label(&self) -> Option<String> {
        if self.local.len() >= MAX_OBJECTS || !eval::reserve_work(1) {
            return None;
        }
        Some(format!("P{}", self.local.len()))
    }

    fn add(&mut self, def: Def) -> Option<Id> {
        let label = self.next_label()?;
        self.local.add(&label, def).ok()
    }

    fn command(&mut self, text: &str, depth: usize) -> Option<Id> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let (name, args) = split_call(text)?;
        // Only fixed-arity, read-only geometry. In particular never run
        // script commands or a user-supplied definition for a property.
        if args.len() > 3
            || !matches!(
                name,
                "Midpoint"
                    | "Center"
                    | "Segment"
                    | "Line"
                    | "Ray"
                    | "Circle"
                    | "Vector"
                    | "Direction"
                    | "UnitVector"
                    | "Distance"
                    | "Length"
                    | "Perpendicular"
                    | "PerpendicularLine"
                    | "OrthogonalLine"
                    | "Parallel"
                    | "Intersect"
                    | "ClosestPoint"
                    | "Point"
                    | "Rotate"
                    | "Dilate"
                    | "Mirror"
                    | "Reflect"
                    | "Translate"
                    | "Shear"
                    | "Stretch"
            )
        {
            return None;
        }
        let mut labels = Vec::new();
        for (i, arg) in args.into_iter().enumerate() {
            if name == "Intersect" && i == 2 && matches!(arg, "1" | "2") {
                labels.push(arg.to_owned());
                continue;
            }
            let id = self.argument(arg, depth + 1)?;
            labels.push(self.local.label(id).to_owned());
        }
        let def = parse_def(&self.local, &format!("{name}({})", labels.join(","))).ok()?;
        self.add(def)
    }

    // Intersection order can depend on a point shared by the two
    // constructions. Reuse its identity, even when coordinates coincide.
    fn point(&mut self, source: Id) -> Option<Id> {
        if let Some(&(_, local)) = self.points.iter().find(|(id, _)| *id == source) {
            return Some(local);
        }
        let local = self.add(Def::FreePoint { x: 0., y: 0. })?;
        if self.evaluate {
            self.local
                .set_walk_variable(local, self.source.stored_value(source));
        }
        self.points.push((source, local));
        Some(local)
    }

    fn carrier(&mut self, source: Id) -> Option<Id> {
        use crate::algo::conic::ConicDef;
        let kind = self.source.kind(source);
        if !self.inputs.contains(&source) {
            self.inputs.push(source);
        }
        let def = match self.source.def(source) {
            Def::Line(a, b) => Some(Def::Line(self.point(a)?, self.point(b)?)),
            Def::CircleThrough { center, through } => Some(Def::CircleThrough {
                center: self.point(center)?,
                through: self.point(through)?,
            }),
            Def::Conic(ConicDef::ThroughThree(a, b, c)) => Some(Def::Conic(
                ConicDef::ThroughThree(self.point(a)?, self.point(b)?, self.point(c)?),
            )),
            _ => None,
        };
        if let Some(def) = def {
            return self.add(def);
        }
        // Other carriers retain their current coefficients and classification.
        let label = self.next_label()?;
        let (value, conic) = if self.evaluate {
            (
                self.source.stored_value(source),
                self.source.conic_fields(source),
            )
        } else {
            (Value::Undefined, None)
        };
        let id = self
            .local
            .add_geometry_snapshot(&label, kind, value, conic)
            .ok()?;
        if self.evaluate && kind == Kind::Line {
            if let Some((x, y)) = self.source.line_start_point(source) {
                self.local.set_frozen_line_start(&label, x, y);
            }
        }
        Some(id)
    }

    fn argument(&mut self, text: &str, depth: usize) -> Option<Id> {
        if let Some(input) = self.source.id(text) {
            if self.source.kind(input) == Kind::Point {
                if !self.inputs.contains(&input) {
                    self.inputs.push(input);
                }
                return self.point(input);
            }
            if matches!(self.source.def(input), Def::XAxis | Def::YAxis) {
                return self.local.id(text);
            }
            if matches!(
                self.source.kind(input),
                Kind::Line | Kind::Circle | Kind::Conic
            ) {
                return self.carrier(input);
            }
        }
        let Some(parsed) = anchor_argument(self.source, text) else {
            return self.command(text, depth);
        };
        let def = match parsed.tys[parsed.root as usize] {
            Ty::Vec if argument_is_vector(self.source, &parsed) => {
                Def::Vector(VectorDef::Free { x: 0., y: 0. })
            }
            Ty::Vec | Ty::Complex => Def::FreePoint { x: 0., y: 0. },
            Ty::Num(_) => Def::Number(0.),
            _ => return None,
        };
        for &input in &parsed.parents {
            if !self.inputs.contains(&input) {
                self.inputs.push(input);
            }
        }
        let id = self.add(def)?;
        // Checking an attachment must not sample a function or its lists.
        if self.evaluate {
            let entry = Entry::new(self.source, parsed, false);
            let lists = reads_list(&entry.nodes, &entry.tys).then(|| eval::Lists::new(Vec::new()));
            let raw = eval::root(self.source, &entry, lists.as_ref()).0;
            let value = match raw {
                Raw::Vec(x, y) | Raw::Complex(x, y) if x.is_finite() && y.is_finite() => {
                    if def.kind() == Kind::Vector {
                        Value::Vector { x, y }
                    } else {
                        Value::Point { x, y }
                    }
                }
                Raw::Num(n) if !n.is_nan() => Value::Number(n),
                _ => Value::Undefined,
            };
            self.local.set_walk_variable(id, value);
        }
        Some(id)
    }
}
