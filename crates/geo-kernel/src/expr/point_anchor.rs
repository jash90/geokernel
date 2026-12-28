//! A saved start point may apply a geometry command to anonymous objects.
//! Resolve just those arguments in a small private construction. The names
//! of the document are resolved against its current objects, and
//! no temporary label can escape into its dependencies.

use super::{
    anchor_argument, argument_is_vector, eval, reads_list, with_evaluation_budget, Construction,
    Def, Entry, Id, Kind, Raw, Ty, Value, VectorDef, MAX_PRESENTATION_WORK,
};
use crate::algo::path::{Geom, PathDef, PathState};
use crate::script::{parse_def, split_call};

const MAX_DEPTH: usize = 16;
const MAX_OBJECTS: usize = 64;

/// Only the expression is written to XML. A live anonymous Point(path)
/// additionally retains its placement, in traversal order for nested calls.
/// The path itself is resolved again in the current construction.
pub(crate) struct SavedPaths {
    step: Option<eval::StepMemory>,
    element_classes: Vec<(u32, Kind)>,
    source: String,
    increment: bool,
    inputs: Vec<Id>,
    states: Vec<Option<PathState>>,
}

impl SavedPaths {
    pub(crate) fn new(c: &Construction, source: &str, increment: bool) -> Option<Self> {
        if source.len() > MAX_PRESENTATION_WORK as usize {
            return None;
        }
        let mut step = (increment
            && ((source.contains("Defined") && source.contains("Integral"))
                || source.contains("Derivative")
                || source.contains(['\'', '’'])))
        .then(eval::StepMemory::default);
        if step.is_none()
            && !(source.contains("Point")
                || (increment
                    && (source.contains("If")
                        || source.contains("Element")
                        || source.contains("Length"))))
        {
            return None;
        }
        let mut states = Vec::new();
        let paths = Paths {
            element_classes: &[],
            previous: [].iter(),
            next: Some(&mut states),
        };
        let mut element_classes = Vec::new();
        let (mut inputs, _) = attached(
            c,
            source,
            increment,
            paths,
            Some(&mut element_classes),
            &mut step,
        )?;
        if step.is_none() && !states.iter().any(Option::is_some) {
            if element_classes.is_empty() {
                return None;
            }
            // The class is fixed at import and never needs a listener.
            inputs.clear();
        }
        Some(Self {
            step,
            element_classes,
            source: source.into(),
            increment,
            inputs,
            states,
        })
    }

    pub(crate) fn derivative_sources(&self) -> impl Iterator<Item = Id> + '_ {
        self.step
            .iter()
            .flat_map(|m| m.derivatives.iter().map(|&(id, _)| id))
    }

    pub(crate) fn commit_derivatives(&self, c: &mut Construction) {
        if let Some(memory) = &self.step {
            for &(source, order) in &memory.derivatives {
                c.remember_step_derivative(source, order);
            }
        }
    }

    pub(crate) fn matches(&self, source: &str) -> bool {
        self.source == source
    }

    pub(crate) fn value(&self, c: &Construction, owner: Id) -> Option<Value> {
        // A shared deadline may have interrupted propagation before this
        // owner. Read from the current carrier and its previous parameter
        // once. Already updated placements must not run pathChanged again.
        if c.anchor_paths.pending.contains(&owner) {
            self.follow(c, Some(&mut Vec::new()), &mut self.step.clone())
        } else {
            self.follow(c, None, &mut self.step.clone())
        }
    }

    fn follow(
        &self,
        c: &Construction,
        next: Option<&mut Vec<Option<PathState>>>,
        step: &mut Option<eval::StepMemory>,
    ) -> Option<Value> {
        let paths = Paths {
            element_classes: &self.element_classes,
            previous: self.states.iter(),
            next,
        };
        attached(c, &self.source, self.increment, paths, None, step).map(|(_, value)| value)
    }
}

// A vector or list has a point expression. A vertical increment can
// measure several anonymous points in one numeric expression.
fn attached(
    c: &Construction,
    source: &str,
    increment: bool,
    paths: Paths<'_>,
    elements: Option<&mut Vec<(u32, Kind)>>,
    memory: &mut Option<eval::StepMemory>,
) -> Option<(Vec<Id>, Value)> {
    if increment {
        return with_evaluation_budget(MAX_PRESENTATION_WORK, || {
            let parsed = super::parse::parse_step_with_paths(c, source, paths).ok()?;
            if let Some(classes) = elements {
                classes.extend(super::point_increment::element_classes(&parsed));
            }
            let parents = parsed.parents.clone();
            let step = super::parsed_step_value(c, parsed, memory)?;
            Some((parents, Value::Number(step)))
        });
    }
    let normalized = crate::script::normalize_calls(c, source);
    run(c, normalized.as_deref().unwrap_or(source), true, paths)
}

/// A change of domain can clamp a parameter. Subsequent edits follow
/// the last position, including when there was no intervening repaint.
/// These listeners never add construction children or change deletion.
#[derive(Default)]
pub(crate) struct Placements {
    owners: std::collections::BTreeMap<Id, SavedPaths>,
    listeners: std::collections::BTreeMap<Id, std::collections::BTreeSet<Id>>,
    pending: std::collections::BTreeSet<Id>,
}

impl Placements {
    pub(crate) fn get(&self, id: &Id) -> Option<&SavedPaths> {
        self.owners.get(id)
    }

    pub(crate) fn assign(&mut self, owner: Id, paths: Option<SavedPaths>) {
        if let Some(old) = self.owners.remove(&owner) {
            self.pending.remove(&owner);
            for parent in old.inputs {
                if let Some(ids) = self.listeners.get_mut(&parent) {
                    ids.remove(&owner);
                    if ids.is_empty() {
                        self.listeners.remove(&parent);
                    }
                }
            }
        }
        if let Some(paths) = paths {
            for &parent in &paths.inputs {
                self.listeners.entry(parent).or_default().insert(owner);
            }
            self.owners.insert(owner, paths);
        }
    }

    pub(crate) fn reload(c: &mut Construction) {
        let owners = std::mem::take(&mut c.anchor_paths).owners;
        // Initial evaluation must see the stored result. In particular
        // an undefined upper bound on the next edit keeps this state.
        let mut sources = std::collections::BTreeSet::new();
        for paths in owners.values() {
            sources.extend(paths.derivative_sources());
        }
        for source in sources {
            c.reload_step_derivatives(source);
        }
        for owner in owners.into_keys() {
            c.remember_anchor_paths(owner);
        }
    }

    pub(crate) fn discard_since(&mut self, first: Id) {
        while let Some((&id, _)) = self.owners.range(first..).next() {
            self.assign(id, None);
        }
    }

    pub(crate) fn changed(&mut self, parent: Id) {
        if let Some(ids) = self.listeners.get(&parent) {
            self.pending.extend(ids.iter().copied());
        }
    }

    pub(crate) fn refresh(
        c: &mut Construction,
        within_budget: &mut dyn FnMut() -> bool,
    ) -> Option<()> {
        while let Some(&owner) = c.anchor_paths.pending.first() {
            if !within_budget() {
                return None;
            }
            let remaining = eval::work_deadline().saturating_sub(super::work_done());
            if remaining == 0 {
                break;
            }
            let refusals = eval::shared_work_refusals();
            let mut next = Vec::new();
            if let Some(paths) = c.anchor_paths.get(&owner) {
                let mut step = paths.step.clone();
                let complete = paths.follow(c, Some(&mut next), &mut step).is_some()
                    && next.len() == paths.states.len();
                // Do not discard this owner or drain the rest of the queue
                // if the shared budget cut a placement short. Normal parse
                // failures with a full allowance cannot block later owners.
                if remaining < MAX_PRESENTATION_WORK
                    && (!complete
                        || eval::shared_work_refusals() != refusals
                        || super::work_done() > eval::work_deadline())
                {
                    break;
                }
                if complete {
                    if let Some(memory) = &step {
                        let previous = paths.step.as_ref().map(|s| &s.derivatives);
                        let requests: Vec<_> = memory
                            .derivatives
                            .iter()
                            .copied()
                            .filter(|pair| previous.is_none_or(|old| !old.contains(pair)))
                            .collect();
                        for (source, order) in requests {
                            c.remember_step_derivative(source, order);
                        }
                    }
                    let paths = c.anchor_paths.owners.get_mut(&owner)?;
                    paths.states = next;
                    paths.step = step;
                }
            }
            c.anchor_paths.pending.remove(&owner);
        }
        Some(())
    }
}

#[derive(Default)]
pub(super) struct Paths<'a> {
    pub(super) element_classes: &'a [(u32, Kind)],
    previous: std::slice::Iter<'a, Option<PathState>>,
    next: Option<&'a mut Vec<Option<PathState>>>,
}

fn charge_vertices(c: &Construction, id: Id) -> bool {
    if !matches!(c.kind(id), Kind::Polygon | Kind::PolyLine) {
        return true;
    }
    let mut left = MAX_PRESENTATION_WORK as usize;
    c.vertices_with_work(id, &mut left).is_some()
        && eval::reserve_work(MAX_PRESENTATION_WORK - left as u64)
}

impl Paths<'_> {
    fn project(&mut self, path: Geom<'_>, point: (f64, f64)) -> Value {
        let saved = self.previous.next().and_then(Option::as_ref);
        if self.next.is_none() {
            if let Some(state) = saved {
                return PathDef::value(state);
            }
        }
        let state =
            crate::algo::path::project_on(&path, point, saved.map_or(0.0, PathState::parameter));
        if let Some(next) = self.next.as_deref_mut() {
            next.push(Some(state));
        }
        PathDef::value(&state)
    }

    fn on_geometry(&mut self, c: &Construction, path: Geom<'_>, parameter: Option<f64>) -> Value {
        let saved = self.previous.next().and_then(Option::as_ref);
        // Painting and export read the last update. A second call to
        // pathChanged can turn an undefined graph point into a defined one.
        if self.next.is_none() {
            if let Some(state) = saved {
                return PathDef::value(state);
            }
        }
        let state = PathDef::place_on(c, path, parameter, saved);
        if let Some(next) = self.next.as_deref_mut() {
            next.push(Some(state));
        }
        PathDef::value(&state)
    }

    fn point(
        &mut self,
        c: &Construction,
        path: Option<Id>,
        parameter: Option<f64>,
        region: bool,
    ) -> Value {
        if let Some(id) = path {
            if !charge_vertices(c, id) {
                return Value::Undefined;
            }
        }
        if parameter.is_some() {
            let path = path.map_or(Geom::Undefined, |id| crate::algo::path::geom(c, id));
            return self.on_geometry(c, path, parameter);
        }
        let saved = self.previous.next().and_then(Option::as_ref);
        // Painting and export read the last update. A second call to
        // pathChanged can turn an undefined graph point into a defined one.
        if self.next.is_none() {
            if let Some(state) = saved {
                return PathDef::value(state);
            }
        }
        let mut state = None;
        let result = if let Some(id) = path {
            if let Some(rows) = (c.kind(id) == Kind::List)
                .then(|| super::coordinate_rows(c, id))
                .flatten()
            {
                rows.row(0)
                    .and_then(crate::algo::point::list_point)
                    .unwrap_or(Value::Undefined)
            } else {
                let def = if region {
                    PathDef::InRegion { region: id }
                } else {
                    PathDef::On { path: id }
                };
                let current = match saved {
                    Some(previous) => def.update(c, previous),
                    None => def.create(c),
                };
                state = Some(current);
                PathDef::value(&current)
            }
        } else {
            Value::Undefined
        };
        if let Some(states) = self.next.as_deref_mut() {
            states.push(state);
        }
        result
    }
}

pub(super) fn nested(c: &Construction, text: &str, evaluate: bool) -> Option<(Vec<Id>, Value)> {
    run(c, text, evaluate, Paths::default())
}

fn run(
    c: &Construction,
    text: &str,
    evaluate: bool,
    mut paths: Paths<'_>,
) -> Option<(Vec<Id>, Value)> {
    if text.len() > MAX_PRESENTATION_WORK as usize || !text.ends_with(')') {
        return None;
    }
    with_evaluation_budget(MAX_PRESENTATION_WORK, || {
        let mut local = Construction::new();
        let [xmin, xmax, ymin, ymax, sx, sy] = c.view();
        local.set_view(xmin, xmax, ymin, ymax, sx, sy);
        let mut anchor = Anchor {
            source: c,
            local,
            inputs: Vec::new(),
            points: Vec::new(),
            paths: &mut paths,
            evaluate,
        };
        let id = anchor.command(text, 0)?;
        (anchor.local.kind(id) == Kind::Point).then(|| (anchor.inputs, anchor.local.value(id)))
    })
}

/// Read an anonymous construction as a measurement in a vertical step.
/// It lives in a separate arena so a label can never escape back into the
/// document. The caller shares one work budget across all such reads.
impl Paths<'_> {
    pub(super) fn measurement(
        &mut self,
        c: &Construction,
        text: &str,
    ) -> Option<(Vec<Id>, super::Node)> {
        let start = self.previous.clone();
        let size = self.next.as_ref().map_or(0, |v| v.len());
        let result = measurement(c, text, self);
        if result.is_none() {
            // The numeric parser can still read the call. A rejected
            // construction must not consume the next point's placement.
            self.previous = start;
            if let Some(next) = self.next.as_deref_mut() {
                next.truncate(size);
            }
        }
        result
    }
}

fn measurement(
    c: &Construction,
    text: &str,
    paths: &mut Paths<'_>,
) -> Option<(Vec<Id>, super::Node)> {
    use super::Node;
    if text.len() > MAX_PRESENTATION_WORK as usize || !eval::reserve_work(1) {
        return None;
    }
    let normalized = crate::script::normalize_expression_calls(c, text);
    let text = normalized.as_deref().unwrap_or(text);
    let mut local = Construction::new();
    let [xmin, xmax, ymin, ymax, sx, sy] = c.view();
    local.set_view(xmin, xmax, ymin, ymax, sx, sy);
    let mut anchor = Anchor {
        source: c,
        local,
        inputs: Vec::new(),
        points: Vec::new(),
        paths,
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
                    Value::Segment { .. } | Value::Ray { .. } => {
                        let (a, b, c) = anchor.local.raw_carrier(id)?;
                        [a, b, c]
                    }
                    Value::Point { x, y } | Value::Vector { x, y } => [x, y, 0.],
                    _ if matches!(
                        anchor.local.kind(id),
                        Kind::Line | Kind::Segment | Kind::Ray | Kind::Point | Kind::Vector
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
        ("Polygon", _) => {
            let id = anchor.command(text, 0)?;
            match anchor.local.stored_value(id) {
                Value::Polygon { area } => Node::Num(area.abs()),
                _ if anchor.local.kind(id) == Kind::Polygon => Node::Num(f64::NAN),
                _ => return None,
            }
        }
        ("Segment", _) | ("Length", [_])
            if name == "Segment"
                || matches!(split_call(args[0]), Some(("Segment" | "Vector", _))) =>
        {
            // A segment can be the numeric operand itself. For instance
            // s/2 becomes Segment[D,E]/2 when the label s is deleted.
            let operand = if name == "Segment" { text } else { args[0] };
            let id = anchor.command(operand, 0)?;
            match anchor.local.stored_value(id).cartesian() {
                Value::Vector { x, y } => Node::Num(x.hypot(y)),
                Value::Segment { x1, y1, x2, y2 } => {
                    Node::Num(crate::algo::measure::segment_length(x1, y1, x2, y2))
                }
                _ if matches!(anchor.local.kind(id), Kind::Segment | Kind::Vector) => {
                    Node::Num(f64::NAN)
                }
                _ => return None,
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

#[derive(Default)]
struct InlineList {
    items: Vec<super::Slot>,
    len: u32,
}

struct Anchor<'a, 'p> {
    source: &'a Construction,
    local: Construction,
    inputs: Vec<Id>,
    points: Vec<(Id, Id)>,
    paths: &'a mut Paths<'p>,
    evaluate: bool,
}

impl Anchor<'_, '_> {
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
            return self.fitted_line(&args, name == "FitLineX", depth);
        }
        // A graph cannot be copied as a coefficient or a point. Borrow
        // the document's own expression and the current list member.
        // Choose one resolver before descending. Retrying failed graph
        // operands as local geometry doubles the work at each nested call.
        if self.borrows_geometry(name, &args) {
            // Allocate first: if projection spends the last unit of
            // work the attachment still exists with an undefined value.
            let id = self.add(Def::FreePoint { x: 0., y: 0. })?;
            let value = self.geometry_point(name, &args, depth)?;
            if self.evaluate {
                self.local.set_walk_variable(id, value);
            }
            return Some(id);
        }
        if name == "Polygon" && !args.is_empty() {
            let ids = args
                .iter()
                .map(|arg| self.argument(arg, depth + 1))
                .collect::<Option<Vec<_>>>()?;
            if !ids.iter().all(|&id| self.local.kind(id) == Kind::Point) {
                return None;
            }
            let list = self.local.store_list(&ids).ok()?;
            return self.add(Def::Polygon(crate::algo::polygon::PolygonDef::Polygon(
                list,
            )));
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

    fn fitted_line(&mut self, args: &[&str], x_on_y: bool, depth: usize) -> Option<Id> {
        let items;
        let arg = match args {
            [list] => *list,
            [_, _, ..] => {
                items = format!("{{{}}}", args.join(","));
                &items
            }
            _ => return None,
        };
        // A literal can contain anonymous construction commands such as
        // ClosestPoint. Evaluate those in the same private construction.
        if let Some(items) = crate::script::split_list_literal(arg) {
            if items.iter().any(|item| {
                matches!(
                    split_call(item),
                    Some((
                        "Point" | "PointIn" | "ClosestPoint" | "Intersect" | "Midpoint",
                        _
                    ))
                )
            }) {
                let id = self.literal_list(&items, depth)?;
                let value = crate::algo::lines::fit_line(self.local.elements(id)?, x_on_y)
                    .unwrap_or(Value::Undefined);
                return self.snapshot_line(value);
            }
        }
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

    fn path_kind(kind: Kind) -> bool {
        matches!(
            kind,
            Kind::Function
                | Kind::Curve
                | Kind::List
                | Kind::Line
                | Kind::Segment
                | Kind::Ray
                | Kind::Circle
                | Kind::Conic
                | Kind::Polygon
                | Kind::PolyLine
                | Kind::Arc
                | Kind::Sector
        )
    }

    fn borrows_geometry(&self, name: &str, args: &[&str]) -> bool {
        let count = match name {
            "Point" | "PointIn" => 1,
            "Centroid" | "Vertex" | "Corner" | "Focus" => {
                return args
                    .first()
                    .and_then(|s| self.source.id(s))
                    .is_some_and(|id| {
                        matches!(
                            self.source.kind(id),
                            Kind::Circle | Kind::Conic | Kind::Polygon | Kind::PolyLine
                        )
                    });
            }
            command if crate::script::is_function_analysis_command(command) => 1,
            "ClosestPoint" | "Intersect" => 2,
            _ => return false,
        };
        args.iter().take(count).any(|arg| {
            if let Some(id) = self.source.id(arg) {
                return (matches!(name, "Point" | "PointIn")
                    && Self::path_kind(self.source.kind(id)))
                    || matches!(self.source.kind(id), Kind::Function | Kind::Curve)
                    || (name != "Intersect" && self.source.kind(id) == Kind::List);
            }
            if Self::is_calculus(arg) {
                return true;
            }
            if name == "ClosestPoint" && matches!(split_call(arg), Some(("Curve" | "Function", _)))
            {
                return true;
            }
            if matches!(name, "Point" | "PointIn")
                && (arg.starts_with('{')
                    || Self::list_operation(arg)
                    || (name == "Point"
                        && (arg.contains('x') || matches!(split_call(arg), Some(("If", _)))))
                    || matches!(
                        split_call(arg),
                        Some((
                            "Line"
                                | "Ray"
                                | "Segment"
                                | "Circle"
                                | "Polygon"
                                | "Curve"
                                | "Function",
                            _
                        ))
                    ))
            {
                return true;
            }
            let Some(("Element", items)) = split_call(arg) else {
                return false;
            };
            if items.first().is_some_and(|s| Self::list_operation(s)) {
                return true;
            }
            items
                .first()
                .and_then(|list| self.source.id(list))
                .is_some_and(|id| {
                    self.source.kind(id) == Kind::List
                        && matches!(
                            self.source.list_type(id),
                            Some(Kind::Function | Kind::Curve)
                        )
                })
        })
    }

    fn list_operation(source: &str) -> bool {
        matches!(
            split_call(source),
            Some((
                "Reverse" | "First" | "Last" | "Take" | "Sort" | "Join" | "Sequence",
                _
            ))
        )
    }

    /// Validate without evaluating any elements. On a value read use the
    /// same bounded list evaluation as an arithmetic start point.
    fn list_expression(&mut self, source: &str, functions: bool) -> Option<InlineList> {
        let parsed = if matches!(split_call(source), Some(("Sequence", _))) {
            // Validate the bound variable and the list body under the
            // same restrictions as a numeric list step.
            let parsed = super::parse::parse_argument(self.source, source).ok()?;
            if parsed.uses_var || parsed.uses_y {
                return None;
            }
            super::point_list_increment(self.source, &parsed)?;
            parsed
        } else {
            anchor_argument(self.source, source)?
        };
        let Ty::List(kind) = parsed.tys[parsed.root as usize] else {
            return None;
        };
        if functions && kind != super::Elem::Function {
            return None;
        }
        for &id in &parsed.parents {
            self.input(id);
        }
        if !self.evaluate {
            return Some(InlineList::default());
        }
        let e = Entry::new(self.source, parsed, false);
        let arena = eval::Lists::new(Vec::new());
        // A slice (First, Last, Take) can refer to a named list in
        // place. Materialize that run and its nested lists before
        // discarding the evaluator that owns their addresses.
        let mut items = Vec::new();
        let Some(len) = eval::root_list(self.source, &e, &arena, &mut items) else {
            return Some(InlineList::default());
        };
        if !eval::reserve_work(items.len() as u64) {
            return Some(InlineList::default());
        }
        Some(InlineList { items, len })
    }

    fn input(&mut self, source: Id) {
        if !self.inputs.contains(&source) {
            self.inputs.push(source);
        }
    }

    fn number(&mut self, source: &str) -> Option<f64> {
        let parsed = anchor_argument(self.source, source)?;
        if !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
            return None;
        }
        for &parent in &parsed.parents {
            self.input(parent);
        }
        if !self.evaluate {
            return Some(0.);
        }
        let entry = Entry::new(self.source, parsed, false);
        Some(super::presentation_value(self.source, &entry).unwrap_or(f64::NAN))
    }

    // Only the list and the index are parents of Element. The selected
    // function can change on each edit or be temporarily unavailable.
    fn operand(&mut self, arg: &str) -> Option<(Kind, Option<Id>)> {
        if let Some(id) = self.source.id(arg) {
            if !matches!(self.source.def(id), Def::XAxis | Def::YAxis) {
                self.input(id);
            }
            return Some((self.source.kind(id), Some(id)));
        }
        let (command, args) = split_call(arg)?;
        if let ("If", [condition, yes, no]) = (command, args.as_slice()) {
            let yes = self.source.id(yes)?;
            let no = self.source.id(no)?;
            let kind = self.source.kind(yes);
            if !Self::path_kind(kind) || kind != self.source.kind(no) {
                return None;
            }
            let parsed = anchor_argument(self.source, condition)?;
            if parsed.tys[parsed.root as usize] != Ty::Bool {
                return None;
            }
            for &parent in &parsed.parents {
                self.input(parent);
            }
            self.input(yes);
            self.input(no);
            if !self.evaluate {
                return Some((kind, None));
            }
            let e = Entry::new(self.source, parsed, false);
            let chosen = match super::presentation_value(self.source, &e) {
                Some(1.) => Some(yes),
                Some(0.) => Some(no),
                _ => None,
            };
            return Some((kind, chosen));
        }
        if command != "Element" {
            return None;
        }
        let [list, n] = args.as_slice() else {
            return None;
        };
        if Self::list_operation(list) {
            let values = self.list_expression(list, true)?;
            let n = self.number(n)?;
            let member = u32::try_from(super::math::element_index(n))
                .ok()
                .filter(|&i| i < values.len)
                .and_then(|i| values.items.get(i as usize)?.object_id())
                .filter(|&id| self.source.kind(id) == Kind::Function);
            return Some((Kind::Function, member));
        }
        let list = self.source.id(list)?;
        let kind @ (Kind::Function | Kind::Curve) = self.source.list_type(list)? else {
            return None;
        };
        self.input(list);
        let n = self.number(n)?;
        let member = if self.evaluate {
            let index = usize::try_from(super::math::element_index(n)).ok();
            index
                .filter(|&i| super::list(self.source, list).is_some_and(|l| i < l.len()))
                .and_then(|i| super::list_slots(self.source, list)?.get(i)?.object_id())
                .filter(|&id| self.source.kind(id) == kind)
        } else {
            None
        };
        Some((kind, member))
    }

    fn literal_list(&mut self, items: &[&str], depth: usize) -> Option<Id> {
        if items.len() > MAX_OBJECTS || !eval::reserve_work(items.len() as u64) {
            return None;
        }
        let mut labels = Vec::new();
        for arg in items {
            let item = self.argument(arg, depth + 1)?;
            labels.push(self.local.label(item).to_owned());
        }
        let label = self.next_label()?;
        super::define(
            &mut self.local,
            &label,
            &format!("{{{}}}", labels.join(",")),
            false,
        )
        .ok()
    }

    fn projection(
        &mut self,
        path: Option<Id>,
        point: &str,
        intersect: bool,
        depth: usize,
    ) -> Option<Value> {
        let id = self.argument(point, depth + 1)?;
        self.project_local(path, id, intersect, false)
    }

    fn project_local(
        &mut self,
        path: Option<Id>,
        id: Id,
        intersect: bool,
        local: bool,
    ) -> Option<Value> {
        use crate::algo::{intersect::points_equal, point::closest_coords};
        if self.local.kind(id) != Kind::Point {
            return None;
        }
        let (Some(path), true, Some((x, y, z))) = (
            path,
            self.evaluate,
            self.local.stored_value(id).point_coords(),
        ) else {
            return Some(Value::Undefined);
        };
        let p = (x / z, y / z);
        let c = if local { &self.local } else { self.source };
        if !intersect && c.kind(path) == Kind::Curve {
            return Some(self.paths.project(crate::algo::path::geom(c, path), p));
        }
        let closest = if c.kind(path) == Kind::Function
            && super::inequality::line_inequality(c, path).is_none()
        {
            crate::algo::curve::closest_graph(c, path, p, true)
        } else {
            closest_coords(c, path, p)
        };
        if intersect && !points_equal(closest, Some(p)) {
            return Some(Value::Undefined);
        }
        Some(closest.map_or(Value::Undefined, |(x, y)| Value::Point { x, y }))
    }

    fn selector(
        &mut self,
        tail: &[&str],
        other: Kind,
        depth: usize,
    ) -> Option<crate::algo::intersect::functions::AnchorSelection> {
        use crate::algo::intersect::functions::AnchorSelection;
        match tail {
            [] => Some(AnchorSelection::First),
            [left, right] if other == Kind::Function || other.is_number() => Some(
                AnchorSelection::Interval(self.number(left)?, self.number(right)?),
            ),
            [arg] => {
                if let Some(n) = self.number(arg) {
                    return Some(AnchorSelection::Index(n));
                }
                if crate::algo::CONIC_OBJECTS.contains(&other) {
                    return None;
                }
                let id = self.argument(arg, depth + 1)?;
                if self.local.kind(id) != Kind::Point {
                    return None;
                }
                let seed = self
                    .local
                    .stored_value(id)
                    .point_coords()
                    .map_or(f64::NAN, |(x, _, z)| x / z);
                Some(AnchorSelection::Seed(seed))
            }
            _ => None,
        }
    }

    fn intersect_inline(
        &mut self,
        path: (Kind, Option<Id>),
        line: &str,
        line_first: bool,
        tail: &[&str],
        depth: usize,
    ) -> Option<Value> {
        use crate::algo::intersect::{curves, functions};
        let (kind, id) = path;
        if !matches!(kind, Kind::Function | Kind::Curve) {
            return None;
        }
        let line = self.argument(line, depth + 1)?;
        let other = self.local.kind(line);
        if other == Kind::Point && tail.is_empty() {
            return self.project_local(id, line, true, false);
        }
        let carrier = crate::algo::CARRIERS.contains(&other);
        if kind == Kind::Curve {
            if !carrier || !tail.is_empty() {
                return None;
            }
        } else if !carrier && !crate::algo::CONIC_OBJECTS.contains(&other) {
            return None;
        }
        let selector = self.selector(tail, other, depth)?;
        let (Some(id), true) = (id, self.evaluate) else {
            return Some(Value::Undefined);
        };
        Some(if kind == Kind::Curve {
            curves::anchor(self.source, id, &self.local, line)
        } else {
            functions::carrier_anchor(self.source, id, &self.local, line, line_first, selector)
        })
    }

    fn shape_point(&mut self, name: &str, source: &str, tail: &[&str]) -> Option<Value> {
        use crate::algo::{
            conic_parts::ConicPartDef,
            polygon::{Count, PolygonDef},
            Group,
        };
        let shape = self.source.id(source)?;
        self.input(shape);
        let kind = self.source.kind(shape);
        let result = match (name, kind, tail) {
            ("Vertex" | "Corner" | "Focus", Kind::Circle | Kind::Conic, []) => {
                let def = if name == "Focus" {
                    ConicPartDef::Focus {
                        conic: shape,
                        which: 0,
                    }
                } else {
                    ConicPartDef::Vertex {
                        conic: shape,
                        which: 0,
                    }
                };
                if !self.evaluate {
                    return Some(Value::Undefined);
                }
                def.compute(self.source)
            }
            (_, Kind::Polygon | Kind::PolyLine, _) => {
                let def = match (name, tail) {
                    ("Centroid", []) if kind == Kind::Polygon => PolygonDef::Centroid(shape),
                    ("Vertex" | "Corner", []) => PolygonDef::VertexAt { poly: shape, k: 0 },
                    ("Vertex" | "Corner", [n]) => PolygonDef::Vertex {
                        poly: shape,
                        index: Count::Literal(self.number(n)?),
                    },
                    _ => return None,
                };
                if !self.evaluate || !charge_vertices(self.source, shape) {
                    return Some(Value::Undefined);
                }
                def.compute(self.source)
            }
            _ => return None,
        };
        Some(result.unwrap_or(Value::Undefined))
    }

    fn coordinate(&mut self, body: &str, variable: &str) -> Option<Entry> {
        let parsed = super::parse::parse_parameter(self.source, body, variable).ok()?;
        if !matches!(parsed.tys[parsed.root as usize], Ty::Num(_))
            || parsed
                .nodes
                .iter()
                .any(|node| !matches!(node, super::Node::Var) && !super::arithmetic_node(node))
        {
            return None;
        }
        for &input in &parsed.parents {
            self.input(input);
        }
        Some(Entry::new(self.source, parsed, true))
    }

    fn is_calculus(text: &str) -> bool {
        matches!(
            split_call(text),
            Some(("Derivative" | "NDerivative" | "Integral", _))
        )
    }

    /// The local construction must never interpret an original object ID
    /// as one of its own. Copy only scalar nodes and replace every number
    /// object with its current value. The named function is the dependency.
    fn local_tree(&self, id: Id) -> Option<super::Parsed> {
        use super::{Lit, Node};
        if self.source.value(id) != Value::Function {
            return None;
        }
        let e = super::function_object_entry(self.source, id)?;
        if !eval::reserve_work(e.nodes.len() as u64) || e.cost > MAX_PRESENTATION_WORK {
            return None;
        }
        let nodes = e
            .nodes
            .iter()
            .map(|&node| match node {
                Node::Obj(n) => Some(Node::Num(self.source.number(n)?)),
                Node::Num(_)
                | Node::MinusOne
                | Node::Degree
                | Node::AngleLiteral(_)
                | Node::Var
                | Node::Bool(_)
                | Node::Bin(..)
                | Node::Un(..)
                | Node::If(..) => Some(node),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        let lits = vec![Lit::default(); nodes.len()];
        super::reparse(&self.local, Kind::Function, &nodes, &lits, e.root)
    }

    /// A valid operand may currently be undefined. Dependency discovery
    /// walks the arguments without building any derivative or integral.
    fn local_function(&mut self, text: &str, depth: usize) -> Option<Option<Id>> {
        use crate::algo::calculus::{derivative_tree, polynomial_antiderivative};
        if depth >= MAX_DEPTH || !eval::reserve_work(1) {
            return None;
        }
        let parsed = if let Some((op @ ("Derivative" | "NDerivative" | "Integral"), args)) =
            split_call(text)
        {
            let (source, order) = match args.as_slice() {
                [source] => (*source, 1),
                [source, n] if op != "Integral" => {
                    let n = self.number(n)?;
                    (*source, super::math::java_round(n) as i32)
                }
                _ => return None,
            };
            let Some(id) = self.local_function(source, depth + 1)? else {
                return Some(None);
            };
            let e = super::function_object_entry(&self.local, id)?;
            if op == "Integral" {
                polynomial_antiderivative(&self.local, e)
            } else if order == 0 {
                Some(super::parsed_of(e))
            } else {
                u32::try_from(order)
                    .ok()
                    .and_then(|n| derivative_tree(&self.local, e, n, op == "Derivative"))
            }
        } else {
            let (Kind::Function, id) = self.operand(text)? else {
                return None;
            };
            if !self.evaluate {
                return Some(None);
            }
            id.and_then(|id| self.local_tree(id))
        };
        let Some(parsed) = parsed else {
            return Some(None);
        };
        if !eval::reserve_work(parsed.nodes.len() as u64) {
            return Some(None);
        }
        let label = self.next_label()?;
        Some(super::function(&mut self.local, &label, parsed, false).ok())
    }

    /// Keep the expressions in the original construction's name space.
    /// This also lets a coordinate call an existing function without
    /// duplicating its tree or importing its other dependencies.
    fn bounded_path(
        &mut self,
        name: &str,
        args: &[&str],
        tail: &[&str],
        project: Option<Id>,
        depth: usize,
    ) -> Option<Value> {
        let c = self.source;
        let mut calculated = None;
        let (coordinates, function, interval);
        let (left, right) = match (name, args) {
            ("Curve", [x, y, parameter, left, right])
                if crate::script::is_identifier(parameter) =>
            {
                coordinates = Some(Box::new([
                    self.coordinate(x, parameter)?,
                    self.coordinate(y, parameter)?,
                ]));
                function = None;
                (left, right)
            }
            ("Function", [body, left, right]) => {
                coordinates = None;
                function = if Self::is_calculus(body) {
                    calculated = self.local_function(body, depth + 1)?;
                    None
                } else if let Some(id) = c.id(body) {
                    if c.kind(id) != Kind::Function {
                        return None;
                    }
                    self.input(id);
                    super::function_object_entry(c, id)
                } else {
                    interval = self.coordinate(body, "x")?;
                    Some(&interval)
                };
                (left, right)
            }
            _ => return None,
        };
        let start = self.number(left)?;
        let end = self.number(right)?;
        let parameter = match tail {
            [n] => Some(self.number(n)?),
            _ => None,
        };
        if !self.evaluate {
            return Some(Value::Undefined);
        }
        let (c, function) = if let Some(id) = calculated {
            (&self.local, super::function_object_entry(&self.local, id))
        } else {
            (c, function)
        };
        let path =
            if !start.is_finite() || !end.is_finite() || (start > end && coordinates.is_none()) {
                Geom::Undefined
            } else if let Some(coordinates) = coordinates.as_deref() {
                Geom::Parametric {
                    c,
                    coordinates,
                    start,
                    end,
                }
            } else if let Some(function) = function {
                Geom::Interval {
                    c,
                    function,
                    start,
                    end,
                }
            } else {
                Geom::Undefined
            };
        if let Some(point) = project {
            let Some((x, y, z)) = self.local.stored_value(point).point_coords() else {
                return Some(Value::Undefined);
            };
            return Some(self.paths.project(path, (x / z, y / z)));
        }
        Some(self.paths.on_geometry(c, path, parameter))
    }

    fn intersect_calculus(
        &mut self,
        left: &str,
        right: &str,
        tail: &[&str],
        depth: usize,
    ) -> Option<Value> {
        use crate::algo::intersect::functions;
        let mut resolve = |text: &str| {
            if Self::is_calculus(text)
                || self
                    .source
                    .id(text)
                    .is_some_and(|id| self.source.kind(id) == Kind::Function)
                || matches!(split_call(text), Some(("Element" | "If", _)))
            {
                Some((Kind::Function, self.local_function(text, depth + 1)?))
            } else {
                let id = self.argument(text, depth + 1)?;
                Some((self.local.kind(id), Some(id)))
            }
        };
        let (a, first) = resolve(left)?;
        let (b, second) = resolve(right)?;
        if !functions::graph_pair(a, b) {
            return None;
        }
        let selected = self.selector(tail, if a == Kind::Function { b } else { a }, depth)?;
        let (Some(first), Some(second)) = (first, second) else {
            return Some(Value::Undefined);
        };
        functions::anchor(&self.local, first, second, selected)
    }

    fn geometry_point(&mut self, name: &str, args: &[&str], depth: usize) -> Option<Value> {
        use crate::algo::intersect::functions;
        match (name, args) {
            (command, [source, tail @ ..])
                if crate::script::is_function_analysis_command(command) =>
            {
                let local = Self::is_calculus(source);
                let function = if local {
                    self.local_function(source, depth + 1)?
                } else {
                    let (Kind::Function, id) = self.operand(source)? else {
                        return None;
                    };
                    id
                };
                let mode = crate::algo::analysis::Mode::parse(command, tail, |s| {
                    self.number(s).ok_or_else(String::new)
                })
                .ok()?;
                Some(match function {
                    Some(id) if self.evaluate => {
                        mode.anchor(if local { &self.local } else { self.source }, id)
                    }
                    _ => Value::Undefined,
                })
            }
            ("Centroid" | "Vertex" | "Corner" | "Focus", [source, tail @ ..]) => {
                self.shape_point(name, source, tail)
            }
            ("Point" | "PointIn", [source, tail @ ..])
                if tail.is_empty() || (name == "Point" && tail.len() == 1) =>
            {
                if name == "Point" {
                    if let Some((head @ ("Curve" | "Function"), args)) = split_call(source) {
                        return self.bounded_path(head, &args, tail, None, depth);
                    }
                }
                if name == "Point" && Self::list_operation(source) {
                    let values = self.list_expression(source, false)?;
                    let parameter = match tail {
                        [n] => Some(self.number(n)?),
                        _ => None,
                    };
                    if !self.evaluate {
                        return Some(Value::Undefined);
                    }
                    let list = super::List::new(&values.items, values.len);
                    if parameter.is_none() {
                        use super::list::{CoordinateLayout, CoordinateRows};
                        if let Some(layout) = CoordinateLayout::of(list) {
                            // Point(list) reads coordinates when the
                            // entries are numeric. As for a named list,
                            // keep a place in the path history even then.
                            self.paths.previous.next();
                            if let Some(next) = self.paths.next.as_deref_mut() {
                                next.push(None);
                            }
                            let rows = CoordinateRows::new(list, layout);
                            return Some(
                                rows.row(0)
                                    .and_then(crate::algo::point::list_point)
                                    .unwrap_or(Value::Undefined),
                            );
                        }
                    }
                    let path = Geom::List {
                        c: self.source,
                        list,
                        depth: super::MAX_DEPTH,
                        order: None,
                    };
                    return Some(self.paths.on_geometry(self.source, path, parameter));
                }
                if name == "Point" && source.contains('x') && self.source.id(source).is_none() {
                    if let Some(function) = self.coordinate(source, "x").filter(|e| e.vars > 0) {
                        let parameter = match tail {
                            [n] => Some(self.number(n)?),
                            _ => None,
                        };
                        if !self.evaluate {
                            return Some(Value::Undefined);
                        }
                        let path = Geom::Interval {
                            c: self.source,
                            function: &function,
                            start: f64::NEG_INFINITY,
                            end: f64::INFINITY,
                        };
                        return Some(self.paths.on_geometry(self.source, path, parameter));
                    }
                }
                let (local, path) = if name == "Point" && Self::is_calculus(source) {
                    (true, self.local_function(source, depth + 1)?)
                } else if let Some(items) = crate::script::split_list_literal(source) {
                    (true, Some(self.literal_list(&items, depth)?))
                } else if let Some((kind, path)) = self.operand(source) {
                    if !Self::path_kind(kind) {
                        return None;
                    }
                    (false, path)
                } else {
                    let path = self.argument(source, depth + 1)?;
                    if !Self::path_kind(self.local.kind(path)) {
                        return None;
                    }
                    (true, Some(path))
                };
                let parameter = match tail {
                    [n] => Some(self.number(n)?),
                    _ => None,
                };
                let c = if local { &self.local } else { self.source };
                let region = name == "PointIn";
                if region
                    && !matches!(
                        path.map(|id| c.kind(id)),
                        Some(Kind::Circle | Kind::Conic | Kind::Polygon | Kind::Arc | Kind::Sector)
                    )
                {
                    return None;
                }
                Some(if self.evaluate {
                    self.paths.point(c, path, parameter, region)
                } else {
                    Value::Undefined
                })
            }
            ("ClosestPoint", [left, right]) => {
                for (path, point) in [(*left, *right), (*right, *left)] {
                    if Self::is_calculus(path) {
                        let graph = self.local_function(path, depth + 1)?;
                        let p = self.argument(point, depth + 1)?;
                        return self.project_local(graph, p, false, true);
                    }
                    if let Some((head @ ("Curve" | "Function"), args)) = split_call(path) {
                        let id = self.argument(point, depth + 1)?;
                        if self.local.kind(id) != Kind::Point {
                            return None;
                        }
                        return self.bounded_path(head, &args, &[], Some(id), depth);
                    }
                }
                if let Some((Kind::Function | Kind::Curve | Kind::List, path)) = self.operand(left)
                {
                    return self.projection(path, right, false, depth);
                }
                let (Kind::Function | Kind::Curve | Kind::List, path) = self.operand(right)? else {
                    return None;
                };
                self.projection(path, left, false, depth)
            }
            ("Intersect", [left, right, tail @ ..]) if tail.len() <= 2 => {
                if Self::is_calculus(left) || Self::is_calculus(right) {
                    return self.intersect_calculus(left, right, tail, depth);
                }
                let Some((a, first)) = self.operand(left) else {
                    let path = self.operand(right)?;
                    return self.intersect_inline(path, left, true, tail, depth);
                };
                let Some((b, second)) = self.operand(right) else {
                    return self.intersect_inline((a, first), right, false, tail, depth);
                };
                if a == Kind::Curve && b == Kind::Curve {
                    let seeds = match tail {
                        [] => None,
                        [u, v] => Some([self.number(u)?, self.number(v)?]),
                        _ => return None,
                    };
                    return Some(match (first, second) {
                        (Some(f), Some(g)) if self.evaluate => {
                            crate::algo::intersect::curves::pair_anchor(self.source, f, g, seeds)
                        }
                        _ => Value::Undefined,
                    });
                }
                if tail.is_empty() {
                    let pair = match (a, b) {
                        (Kind::Curve, kind) if crate::algo::CARRIERS.contains(&kind) => {
                            Some((first, second))
                        }
                        (kind, Kind::Curve) if crate::algo::CARRIERS.contains(&kind) => {
                            Some((second, first))
                        }
                        _ => None,
                    };
                    if let Some((Some(curve), Some(line))) = pair {
                        return Some(if self.evaluate {
                            crate::algo::intersect::curves::anchor(
                                self.source,
                                curve,
                                self.source,
                                line,
                            )
                        } else {
                            Value::Undefined
                        });
                    }
                    match (a, b) {
                        (Kind::Function | Kind::Curve, Kind::Point) => {
                            return self.projection(first, right, true, depth)
                        }
                        (Kind::Point, Kind::Function | Kind::Curve) => {
                            return self.projection(second, left, true, depth)
                        }
                        _ => {}
                    }
                }
                if !functions::graph_pair(a, b) {
                    return None;
                }
                let selected =
                    self.selector(tail, if a == Kind::Function { b } else { a }, depth)?;
                if !self.evaluate {
                    return Some(Value::Undefined);
                }
                let (Some(first), Some(second)) = (first, second) else {
                    return Some(Value::Undefined);
                };
                functions::anchor(self.source, first, second, selected)
            }
            _ => None,
        }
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
        // Preserve the type of an anonymous carrier when its numeric
        // interpretation (for example a segment length) also parses.
        if let Some((name, args)) = split_call(text) {
            if matches!(name, "Segment" | "Line" | "Ray" | "Circle")
                || self.borrows_geometry(name, &args)
            {
                return self.command(text, depth);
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
