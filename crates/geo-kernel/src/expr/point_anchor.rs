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

/// Read an anonymous construction as a measurement in a vertical step.
/// It lives in a separate arena so a label can never escape back into the
/// document. The caller shares one work budget across all such reads.
pub(super) fn measurement(c: &Construction, text: &str) -> Option<(Vec<Id>, super::Node)> {
    use super::Node;
    if text.len() > MAX_PRESENTATION_WORK as usize || !eval::reserve_work(1) {
        return None;
    }
    let normalized = crate::script::normalize_expression_calls(c, text);
    let text = normalized.as_deref().unwrap_or(text);
    let mut anchor = Anchor {
        source: c,
        local: Construction::new(),
        inputs: Vec::new(),
        points: Vec::new(),
        evaluate: true,
    };
    let (name, args) = split_call(text)?;
    let value = match (name, args.as_slice()) {
        ("x" | "y" | "z" | "IsDefined" | "Defined", [arg]) => {
            let id = if super::equation::has_equation_separator(arg) {
                anchor.argument(arg, 0)?
            } else {
                anchor.command(arg, 0)?
            };
            let value = anchor.local.stored_value(id);
            if matches!(name, "IsDefined" | "Defined") {
                Node::Bool(value.is_defined())
            } else {
                let xyz = match value.cartesian() {
                    Value::Line { a, b, c } => [a, b, c],
                    Value::Point { x, y } | Value::Vector { x, y } => [x, y, 0.],
                    _ if matches!(
                        anchor.local.kind(id),
                        Kind::Line | Kind::Point | Kind::Vector
                    ) =>
                    {
                        [f64::NAN; 3]
                    }
                    _ => return None,
                };
                Node::Num(
                    xyz[match name {
                        "x" => 0,
                        "y" => 1,
                        _ => 2,
                    }],
                )
            }
        }
        ("Slope" | "Distance", _) => {
            let id = anchor.command(text, 0)?;
            if anchor.local.kind(id) != Kind::Number {
                return None;
            }
            Node::Num(anchor.local.number(id).unwrap_or(f64::NAN))
        }
        _ => return None,
    };
    Some((anchor.inputs, value))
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
        // parse_def dispatches construction definitions only. The caller
        // supplies a private construction and a shared work deadline.
        if args.len() > MAX_OBJECTS || !eval::reserve_work(args.len() as u64) {
            return None;
        }
        if matches!(name, "FitLine" | "FitLineY" | "FitLineX") {
            return self.fitted_line(&args, name == "FitLineX");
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

    fn snapshot_line(&mut self, value: Value) -> Option<Id> {
        let label = self.next_label()?;
        self.local
            .add_geometry_snapshot(&label, Kind::Line, value, None)
            .ok()
    }

    fn fitted_line(&mut self, args: &[&str], x_on_y: bool) -> Option<Id> {
        let items;
        let arg = match args {
            [list] => *list,
            [_, _, ..] => {
                items = format!("{{{}}}", args.join(","));
                &items
            }
            _ => return None,
        };
        let parsed = super::parse::parse_argument(self.source, arg).ok()?;
        if parsed.uses_var
            || parsed.uses_y
            || !matches!(parsed.tys[parsed.root as usize], Ty::List(_))
        {
            return None;
        }
        super::point_list_increment(self.source, &parsed)?;
        for &id in &parsed.parents {
            if !self.inputs.contains(&id) {
                self.inputs.push(id);
            }
        }
        if !self.evaluate {
            return self.snapshot_line(Value::Undefined);
        }
        let entry = Entry::new(self.source, parsed, false);
        let arena = eval::Lists::new(Vec::new());
        let ctx = eval::Ctx::<true> {
            meter: Some(&arena),
            lists: Some(&arena),
            ..eval::Ctx::new(self.source, &entry, &eval::Env::None)
        };
        let (start, len) = ctx.list(entry.root).unwrap_or_default();
        if arena.over() || super::work_done().saturating_add(u64::from(len)) > eval::work_deadline()
        {
            return None;
        }
        // A run can borrow a construction list. Its start is an arena
        // address, not necessarily an offset into the scratch buffer.
        let value = arena.with_list(self.source, start, len, |list| {
            Some(crate::algo::lines::fit_line(list, x_on_y).unwrap_or(Value::Undefined))
        })?;
        self.snapshot_line(value)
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
            Def::Segment(a, b) => Some(Def::Segment(self.point(a)?, self.point(b)?)),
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
            if matches!(self.source.def(input), Def::Segment(..))
                || matches!(
                    self.source.kind(input),
                    Kind::Line | Kind::Circle | Kind::Conic
                )
            {
                return self.carrier(input);
            }
        }
        if super::equation::has_equation_separator(text) {
            let (inputs, value, conic) =
                super::equation::presentation_geometry(self.source, text, self.evaluate)?;
            for input in inputs {
                if !self.inputs.contains(&input) {
                    self.inputs.push(input);
                }
            }
            let label = self.next_label()?;
            let kind = if conic.is_some() {
                Kind::Conic
            } else {
                Kind::Line
            };
            return self
                .local
                .add_geometry_snapshot(&label, kind, value, conic)
                .ok();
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
