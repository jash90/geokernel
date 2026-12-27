// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoBarChart.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoBoxPlot.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMedian.java
// source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBarGraph.java
// source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBoxPlot.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

use crate::expr::{self, Element, IntersectionWork, List};
use crate::kernel::{Construction, Def, Error, Id, IdList, Kind, Value};
use crate::script::split_call;
use std::cell::Cell;

mod histogram;
mod plots;

use self::histogram::Histogram;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Bar,
    Box,
    Histogram,
    HistogramRight,
    FrequencyPolygon,
    Stick,
    Step,
    Line,
    Dot,
    Residual,
    NormalQuantile,
    Pie,
}

impl Command {
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "BarChart" => Self::Bar,
            "BoxPlot" => Self::Box,
            "Histogram" => Self::Histogram,
            "HistogramRight" => Self::HistogramRight,
            "FrequencyPolygon" => Self::FrequencyPolygon,
            "StickGraph" => Self::Stick,
            "StepGraph" => Self::Step,
            "LineGraph" => Self::Line,
            "DotPlot" => Self::Dot,
            "ResidualPlot" => Self::Residual,
            "NormalQuantilePlot" => Self::NormalQuantile,
            "PieChart" => Self::Pie,
            _ => return None,
        })
    }

    fn has_parts(self) -> bool {
        matches!(self, Self::Bar | Self::Stick | Self::Step | Self::Pie)
    }

    fn forms(self) -> &'static [&'static [Kind]] {
        use Kind::{Boolean as B, Function as F, List as L, Number as N, Point as P};
        const HISTOGRAM: &[&[Kind]] = &[
            &[L, L],
            &[L, L, B],
            &[L, L, B, N],
            &[B, L, L, B],
            &[B, L, L, B, N],
            &[B, L, L, L, B],
            &[B, L, L, L, B, N],
        ];
        match self {
            Self::Bar => &[&[L, N], &[L, L], &[N, N, L], &[L, L, N], &[L, N, N]],
            Self::Box => &[
                &[N, N, L],
                &[N, N, L, B],
                &[N, N, L, L],
                &[N, N, L, L, B],
                &[N, N, N, N, N, N, N],
            ],
            Self::Histogram | Self::HistogramRight | Self::FrequencyPolygon => HISTOGRAM,
            Self::Line => &[&[L, L]],
            Self::Dot => &[&[L], &[L, B], &[L, N], &[L, B, N]],
            Self::Residual => &[&[L, F]],
            Self::NormalQuantile => &[&[L]],
            Self::Pie => &[&[L], &[L, P], &[L, P, N]],
            Self::Stick => &[&[L], &[L, B], &[L, L], &[L, L, B]],
            Self::Step => &[
                &[L],
                &[L, B],
                &[L, L],
                &[L, B, N],
                &[L, L, B],
                &[L, L, B, N],
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartDef {
    command: Command,
    pub(crate) args: IdList,
}

impl ChartDef {
    pub(crate) fn reads_view(self, c: &Construction) -> bool {
        self.command == Command::Dot
            && c.list(self.args)
                .get(1)
                .is_some_and(|&id| c.kind(id) == Kind::Boolean)
    }

    pub(crate) fn kind(self) -> Kind {
        match self.command {
            Command::FrequencyPolygon => Kind::PolyLine,
            Command::Line => Kind::Function,
            Command::Dot | Command::Residual | Command::NormalQuantile => Kind::List,
            Command::Pie => Kind::PieChart,
            _ => Kind::Number,
        }
    }

    /// The reference's output implements ChartStyleGeo for these commands.
    pub fn has_bar_style(self) -> bool {
        self.command.has_parts()
    }

    /// The inputs of this chart beside the ones of `other`, when both have the
    /// same command and number of inputs (`AlgoElement.isCompatible`). A pie
    /// has a centre also when its command names none.
    pub(crate) fn inputs_beside(
        self,
        other: Self,
        c: &Construction,
    ) -> Option<Vec<[Option<Id>; 2]>> {
        let inputs = |chart: Self| {
            let args = c.list(chart.args);
            let center = chart.command == Command::Pie && args.len() == 1;
            let args = args.iter().copied().map(Some);
            args.chain(center.then_some(None)).collect::<Vec<_>>()
        };
        let (old, new) = (inputs(self), inputs(other));
        (self.command == other.command && old.len() == new.len())
            .then(|| old.into_iter().zip(new).map(|(a, b)| [a, b]).collect())
    }

    /// The reference allows fixing a box plot even when it is visible.
    pub fn is_box_plot(self) -> bool {
        self.command == Command::Box
    }

    pub(crate) fn check(self, c: &Construction) -> Result<(), Error> {
        let args = c.list(self.args);
        if self.command.forms().iter().any(|form| {
            form.len() == args.len()
                && form
                    .iter()
                    .zip(args)
                    .all(|(&kind, &id)| c.exists(id) && same_kind(kind, c.kind(id)))
        }) {
            Ok(())
        } else {
            Err(Error::UnknownObject)
        }
    }

    /// Each scan, sort and produced mark consumes work before it runs.
    pub(crate) fn compute(self, c: &Construction, owner: Option<Id>) -> ChartData {
        let mut data = self.compute_unpositioned(c, owner);
        let window = match data.dot_views {
            Some([false, false]) => return data,
            Some([_, true]) => c.second_view().unwrap_or_else(|| c.view()),
            Some([true, false]) => c.view(),
            None => c.dot_plot_view(owner),
        };
        data.position_dots(window);
        data
    }

    pub(crate) fn compute_unpositioned(self, c: &Construction, owner: Option<Id>) -> ChartData {
        let work = IntersectionWork::new();
        let inputs = Inputs {
            c,
            work: &work,
            counted: Cell::new(None),
        };
        let args = c.list(self.args);
        let previous = owner.and_then(|id| c.chart(id));
        let dot_views = previous.and_then(|data| data.dot_views);
        let data = match self.command {
            Command::Bar => inputs.bar_chart(args),
            Command::Box => inputs.box_plot(args),
            Command::Histogram | Command::HistogramRight | Command::FrequencyPolygon => {
                Histogram::compute(&inputs, args, self.command == Command::HistogramRight)
                    .and_then(|hist| hist.output(self.command, &work, previous))
            }
            Command::Stick | Command::Step => inputs.stick_or_step(args, self.command),
            Command::Line => inputs.line_graph(args),
            Command::Dot => {
                let point_size = owner.and_then(|id| c.appearance(id).point_size);
                inputs.dot_plot(args, point_size)
            }
            Command::Residual => inputs.residual_plot(args),
            Command::NormalQuantile => inputs.normal_quantile(args),
            Command::Pie => inputs.pie_chart(args),
        };
        let mut data = ChartData {
            dot_views,
            ..data.unwrap_or_default()
        };
        // `GeoPieChart.setUndefined` drops the slices, while a bar chart
        // keeps the last count it was given.
        data.parts = match &data.pie {
            Some(pie) => pie.fractions.len(),
            None if self.command == Command::Pie => 0,
            None => (inputs.counted.get())
                .or_else(|| previous.map(|data| data.parts))
                .unwrap_or(0),
        };
        data
    }
}

/// Whether the command `name` makes a chart whose bars or slices have
/// styles of their own.
pub fn makes_parts(name: &str) -> bool {
    Command::of(name).is_some_and(Command::has_parts)
}

fn same_kind(expected: Kind, actual: Kind) -> bool {
    expected == actual || (expected == Kind::Number && actual.is_number())
}

pub(crate) fn define(
    c: &mut Construction,
    label: &str,
    name: &str,
    args: &[&str],
) -> Option<Result<Id, String>> {
    let command = Command::of(name)?;
    Some((|| {
        if command == Command::NormalQuantile
            && args.first().is_some_and(|arg| {
                !arg.starts_with('{') && c.id(arg).is_none_or(|id| c.kind(id) != Kind::List)
            })
        {
            let source = format!("{{{}}}", args.join(", "));
            return define(c, label, name, &[&source]).expect("known command");
        }
        if command == Command::Bar {
            if let [a, b, expression, variable, from, to, step @ ..] = args {
                if step.len() <= 1 {
                    let step = step.first().map_or(String::new(), |s| format!(", {s}"));
                    let sequence =
                        format!("Sequence({expression}, {variable}, {from}, {to}{step})");
                    return define(c, label, name, &[a, b, &sequence]).expect("known command");
                }
            }
        }
        for form in command.forms() {
            let prefix = matches!(command, Command::Histogram | Command::HistogramRight)
                && args.len() == 6
                && **form
                    == [
                        Kind::Boolean,
                        Kind::List,
                        Kind::List,
                        Kind::Boolean,
                        Kind::Number,
                    ];
            if (form.len() != args.len() && !prefix)
                || (command == Command::FrequencyPolygon && form.len() == 6)
            {
                continue;
            }
            let checkpoint = c.checkpoint();
            let mut ids = [Id(0); 7];
            let mut resolved = true;
            for (i, (&arg, &kind)) in args.iter().zip(*form).enumerate() {
                let id = c
                    .id(arg)
                    .filter(|&id| same_kind(kind, c.kind(id)))
                    .or_else(|| {
                        let label = format!("\0chart_arg{}", c.len());
                        if kind == Kind::Function {
                            expr::define_function(c, &label, arg, "x").ok()
                        } else {
                            expr::argument_object(c, arg, &label, kind)
                                .then(|| c.id(&label))
                                .flatten()
                        }
                    });
                if let Some(id) = id {
                    ids[i] = id;
                } else {
                    resolved = false;
                    break;
                }
            }
            if resolved {
                return c
                    .add_with_list(label, &ids[..form.len()], |args| {
                        Def::Chart(ChartDef { command, args })
                    })
                    .map_err(|e| e.to_string());
            }
            c.discard_since(checkpoint);
        }
        Err(format!("unsupported {name} arguments"))
    })())
}

pub(crate) fn exec(c: &mut Construction, label: &str, rhs: &str) -> Option<Result<Id, String>> {
    let name = rhs.split_once('(')?.0.trim();
    Command::of(name)?;
    let (name, args) = split_call(rhs)?;
    define(c, label, name, &args)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChartMark {
    Bar { left: f64, right: f64, height: f64 },
    Segment([(f64, f64); 2]),
    Point { at: (f64, f64), open: bool },
    Cross((f64, f64)),
    Box { x: [f64; 2], y: [f64; 2] },
}

impl ChartMark {
    pub fn bounds(marks: &[Self]) -> Option<[f64; 4]> {
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let mut include = |(x, y): (f64, f64)| {
            if x.is_finite() && y.is_finite() {
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x);
                bounds[3] = bounds[3].max(y);
            }
        };
        for &mark in marks {
            match mark {
                ChartMark::Bar {
                    left,
                    right,
                    height,
                } => {
                    include((left, 0.0));
                    include((right, height));
                }
                ChartMark::Box {
                    x: [left, right],
                    y: [bottom, top],
                } => {
                    include((left, bottom));
                    include((right, top));
                }
                ChartMark::Segment([a, b]) => {
                    include(a);
                    include(b);
                }
                ChartMark::Cross(at) | ChartMark::Point { at, .. } => include(at),
            }
        }
        bounds[0].is_finite().then_some(bounds)
    }
}

/// Tables use the original categories. Two bars can have identical
/// coordinates even though their text, or the histogram heading, changed.
#[derive(Debug, PartialEq)]
pub(crate) enum FrequencySource {
    Histogram(Box<Histogram>),
    Bars(Vec<(BarLabel, f64)>),
}

#[derive(Debug, PartialEq)]
pub(crate) enum BarLabel {
    Number(f64),
    Angle(f64),
    Text(expr::TextItem),
}

impl BarLabel {
    // The label comes from GeoElement.toValueString, independently of
    // the horizontal coordinate used to paint the bar.
    fn read(list: List<'_>, i: usize, x: f64) -> Self {
        match list.get(i) {
            Some(Element::Value(Kind::Angle, Value::Number(angle))) => Self::Angle(angle),
            _ => list.text_item(i).map_or(Self::Number(x), Self::Text),
        }
    }
}

#[derive(Debug)]
pub struct ChartData {
    pub(crate) frequency: Option<FrequencySource>,
    revision: u64,
    pub(crate) value: Value,
    pub marks: Vec<ChartMark>,
    pub(crate) vertices: Vec<(f64, f64)>,
    pub(crate) slots: Vec<expr::Slot>,
    pub dot_stack: Option<DotStack>,
    pub(crate) dot_views: Option<[bool; 2]>,
    pub pie: Option<Pie>,
    parts: usize,
    /// Path marks per row. Point marks follow all paths and have no part.
    part_marks: usize,
}

impl ChartData {
    /// The last value of a line graph (`AlgoLineGraph` keeps the y list
    /// as the data of its function), `None` for the other charts.
    pub(crate) fn line_graph_last(&self) -> Option<f64> {
        (self.value == Value::Function)
            .then(|| self.vertices.last().map(|v| v.1))
            .flatten()
    }
}

impl Default for ChartData {
    fn default() -> Self {
        Self {
            revision: 0,
            frequency: None,
            value: Value::Undefined,
            marks: Vec::new(),
            vertices: Vec::new(),
            slots: Vec::new(),
            dot_stack: None,
            dot_views: None,
            pie: None,
            parts: 0,
            part_marks: 0,
        }
    }
}

impl ChartData {
    pub(crate) fn position_dots(&mut self, [_, _, _, _, xscale, yscale]: [f64; 6]) -> bool {
        let Some(stack) = &self.dot_stack else {
            return false;
        };
        let mut changed = false;
        for (slot, (x, y)) in self.slots.iter_mut().zip(stack.dots(xscale, yscale)) {
            let new = expr::Slot::coords(Kind::Point, x, y);
            changed |= !expr::same_slots(std::slice::from_ref(slot), std::slice::from_ref(&new));
            *slot = new;
        }
        if changed {
            self.marks.clear();
            self.marks
                .extend(stack.dots(xscale, yscale).filter_map(|at| {
                    (at.0.is_finite() && at.1.is_finite())
                        .then_some(ChartMark::Point { at, open: false })
                }));
        }
        changed
    }

    /// The bars or slices with a style of their own
    /// (`ChartStyleGeo.getIntervals`). An undefined pie has none; an
    /// undefined bar, stick or step graph has as many as when it last went
    /// through its rows.
    pub fn parts(&self) -> usize {
        self.parts
    }

    /// The part, from 1, the mark at `index` belongs to. The points of a
    /// stick or step graph take the style of the object.
    pub fn part_of(&self, index: usize) -> Option<usize> {
        match self.marks.get(index)? {
            ChartMark::Point { .. } => None,
            _ => Some(index.checked_div(self.part_marks)? + 1),
        }
    }

    pub(crate) fn keep_parts(&mut self, parts: usize) {
        self.parts = parts;
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn bump_revision(&mut self) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.revision = NEXT.fetch_add(1, Ordering::Relaxed);
    }

    /// DrawBarGraph sizes stick and step endpoints from the line width.
    /// The point size of other lists is independent of the outline.
    pub fn point_radius(&self, line_thickness: i32, list_radius: f64) -> f64 {
        match (&self.dot_stack, self.parts()) {
            (Some(stack), _) => stack.radius(),
            (None, 0) => list_radius,
            _ => f64::from(2 + (line_thickness.saturating_add(1)) / 3),
        }
    }

    pub fn render_marks(&self, xscale: f64, yscale: f64) -> impl Iterator<Item = ChartMark> + '_ {
        self.marks
            .iter()
            .take(if self.dot_stack.is_some() {
                0
            } else {
                self.marks.len()
            })
            .copied()
            .chain(self.dot_stack.iter().flat_map(move |stack| {
                stack
                    .dots(xscale, yscale)
                    .map(|at| ChartMark::Point { at, open: false })
            }))
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        self.value == other.value
            && self.marks == other.marks
            && self.frequency == other.frequency
            && self.vertices == other.vertices
            && self.dot_stack == other.dot_stack
            && self.parts == other.parts
            && match (&self.pie, &other.pie) {
                (Some(a), Some(b)) => a.same(b),
                (None, None) => true,
                _ => false,
            }
            && expr::same_slots(&self.slots, &other.slots)
    }

    /// The world extent used to fit a chart to the initial view.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        if let Some(pie) = &self.pie {
            let (x, y) = pie.center;
            let r = pie.radius.abs();
            return Some([x - r, y - r, x + r, y + r]);
        }
        ChartMark::bounds(&self.marks)
    }

    pub(crate) fn function_domain(&self) -> Option<(f64, f64)> {
        let left = self.vertices.first()?.0;
        let right = self.vertices.last()?.0;
        (self.value == Value::Function).then_some((left, right))
    }

    pub(crate) fn sample(&self, x: f64) -> f64 {
        if !x.is_finite() {
            return f64::NAN;
        }
        match self
            .vertices
            .binary_search_by(|p| p.0.partial_cmp(&x).expect("finite knots"))
        {
            Ok(i) => self.vertices[i].1,
            Err(i) if i > 0 && i < self.vertices.len() => {
                let ((a, y), (b, z)) = (self.vertices[i - 1], self.vertices[i]);
                y + (x - a) / (b - a) * (z - y)
            }
            Err(_) => f64::NAN,
        }
    }

    fn number(value: f64, marks: Vec<ChartMark>) -> Option<Self> {
        value.is_finite().then(|| Self {
            value: Value::Number(value),
            marks,
            ..Self::default()
        })
    }

    fn with_part_marks(self, part_marks: usize) -> Self {
        Self { part_marks, ..self }
    }
}

struct Inputs<'a> {
    c: &'a Construction,
    work: &'a IntersectionWork,
    /// What the reference gave `setIntervals`, which it calls before it
    /// finds an undefined row.
    counted: Cell<Option<usize>>,
}

impl Inputs<'_> {
    fn list(&self, id: Id) -> Option<List<'_>> {
        let list = self.c.elements(id)?;
        self.work.charge(list.len() as u64).then_some(list)
    }

    fn number(&self, id: Id) -> Option<f64> {
        match self.c.value(id) {
            Value::Number(v) if v.is_finite() => Some(v),
            _ => None,
        }
    }

    fn flag(&self, id: Id) -> bool {
        self.c.value(id) == Value::Bool(true)
    }

    fn numbers(&self, id: Id) -> Option<Vec<f64>> {
        self.list(id)?.iter().map(number).collect()
    }

    fn bar_chart(&self, args: &[Id]) -> Option<ChartData> {
        match args {
            &[a, b, values] if self.c.kind(a).is_number() => {
                let list = self.list(values)?;
                let count = list.len().min(10_000);
                if count == 0 || !self.work.charge(count as u64) {
                    return None;
                }
                if self.c.value(a).is_defined() && self.c.value(b).is_defined() {
                    self.counted.set(Some(count));
                }
                let (a, b) = (self.number(a)?, self.number(b)?);
                let width = (b - a) / count as f64;
                let mut sum = 0.0;
                let mut bars = Vec::with_capacity(count);
                let mut labels = Vec::with_capacity(count);
                for (i, item) in list.iter().take(count).enumerate() {
                    let h = match item {
                        Element::Value(Kind::Number | Kind::Angle, _) => number(item)?,
                        _ => 0.0,
                    };
                    sum += h;
                    bars.push(bar(a + i as f64 * width, width, h));
                    // AlgoBarChart.computeWithExpression uses half the bar
                    // width per index for these labels, starting at a.
                    labels.push((BarLabel::Number(a + i as f64 * width / 2.0), h));
                }
                let mut data = ChartData::number(sum * width, bars)?.with_part_marks(1);
                data.frequency = Some(FrequencySource::Bars(labels));
                Some(data)
            }
            &[data, width] | &[data, width, _] if self.c.kind(width).is_number() => {
                let width = self.number(width).filter(|w| *w >= 0.0)?;
                let scale = args.get(2).map_or(Some(1.0), |&id| self.number(id))?;
                let list = self.list(data)?;
                // AlgoFrequency requires numeric or text data. An angle
                // list leaves its two result lists empty, so the chart
                // has zero intervals and the table still has a header.
                if !self.work.charge(list.len() as u64) {
                    return None;
                }
                if list
                    .iter()
                    .any(|e| matches!(e, Element::Value(Kind::Angle, _)))
                {
                    self.counted.set(Some(0));
                    return self.bars(std::iter::empty(), width);
                }
                let rows = frequencies(list, self.work, |x, count, label| {
                    (x, count as f64 * scale, label)
                })?;
                self.counted.set(Some(rows.len()));
                self.bars(rows.into_iter(), width)
            }
            &[x, y] | &[x, y, _] => {
                self.count_frequency_table(x, y, args.get(2).copied());
                let rows = self.xy(x, y, true)?;
                let width = if let Some(&id) = args.get(2) {
                    self.number(id).filter(|v| *v >= 0.0)?
                } else {
                    match rows.as_slice() {
                        [_, (x1, _), ..]
                            if matches!(
                                self.c.elements(x)?.get(1)?,
                                Element::Value(Kind::Number | Kind::Angle, _)
                            ) =>
                        {
                            *x1 - rows[0].0
                        }
                        [_, _, ..] => 1.0,
                        [_] => 0.5,
                        [] => return None,
                    }
                };
                let source = self.c.elements(x)?;
                self.bars(
                    rows.into_iter()
                        .enumerate()
                        .map(|(i, (x, height))| (x, height, BarLabel::read(source, i, x))),
                    width,
                )
            }
            _ => None,
        }
    }

    /// The checks of `computeWithFrequency` up to `setIntervals`.
    fn count_frequency_table(&self, x: Id, y: Id, width: Option<Id>) {
        let (Some(x), Some(y)) = (self.c.elements(x), self.c.elements(y)) else {
            return;
        };
        let has_width = match width {
            Some(id) => matches!(self.c.value(id), Value::Number(width) if width >= 0.0),
            None => match x.get(1) {
                Some(Element::Value(Kind::Number | Kind::Angle, second)) => {
                    let first = matches!(x.get(0), Some(Element::Value(_, Value::Number(_))));
                    first && second.is_defined()
                }
                _ => true,
            },
        };
        if !x.is_empty() && x.len() == y.len() && has_width {
            self.counted.set(Some(x.len()));
        }
    }

    fn xy(&self, x: Id, y: Id, equal_length: bool) -> Option<Vec<(f64, f64)>> {
        let (x, y) = (self.list(x)?, self.list(y)?);
        if y.len() < x.len() || (equal_length && x.len() != y.len()) {
            return None;
        }
        x.iter()
            .zip(y.iter())
            .enumerate()
            .map(|(i, (x, y))| {
                let x = match x {
                    Element::Value(Kind::Number | Kind::Angle, _) => number(x)?,
                    _ => (i + 1) as f64,
                };
                Some((x, number(y)?))
            })
            .collect()
    }

    fn bars(
        &self,
        rows: impl ExactSizeIterator<Item = (f64, f64, BarLabel)>,
        width: f64,
    ) -> Option<ChartData> {
        if !self.work.charge(rows.len() as u64) {
            return None;
        }
        let mut sum = 0.0;
        let (marks, labels) = rows
            .map(|(x, height, label)| {
                sum += height;
                (bar(x - width * 0.5, width, height), (label, height))
            })
            .unzip();
        let mut data = ChartData::number(sum.abs() * width, marks)?.with_part_marks(1);
        data.frequency = Some(FrequencySource::Bars(labels));
        Some(data)
    }

    fn box_plot(&self, args: &[Id]) -> Option<ChartData> {
        let &[offset, height, data, ..] = args else {
            return None;
        };
        let (offset, height) = (self.number(offset)?, self.number(height)?);
        let y = [offset - height, offset + height];
        let mut marks = Vec::new();
        let [min, q1, median, q3, max] = match args {
            &[_, _, min, q1, med, q3, max] => [
                self.number(min)?,
                self.number(q1)?,
                self.number(med)?,
                self.number(q3)?,
                self.number(max)?,
            ],
            _ => {
                let values = self.numbers(data)?;
                if values.len() < 2 || !sort_work(self.work, values.len()) {
                    return None;
                }
                let weighted = args.len() == 5;
                if args.len() == 4 && self.c.kind(args[3]) == Kind::List {
                    // This signature has no defined result in GeoGebra.
                    return None;
                }
                let weights = if weighted {
                    self.numbers(args[3])?
                } else {
                    vec![1.0; values.len()]
                };
                if weights.len() != values.len() || weights.iter().any(|&n| n < 0.0) {
                    return None;
                }
                let mut samples: Vec<_> = values.into_iter().zip(weights).collect();
                samples.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let mut total = 0usize;
                let mut ends = Vec::with_capacity(samples.len());
                for &(_, weight) in &samples {
                    total = total.checked_add(weight as i32 as usize)?;
                    ends.push(total);
                }
                if total < 2 || total > i32::MAX as usize {
                    return None;
                }
                let at = |i| samples[ends.partition_point(|&end| end <= i)].0;
                let median_of = |start: usize, size: usize| {
                    let middle = start + size / 2;
                    if size.is_multiple_of(2) {
                        (at(middle - 1) + at(middle)) * 0.5
                    } else {
                        at(middle)
                    }
                };
                let q1 = median_of(0, total / 2);
                let median = median_of(0, total);
                let q3 = median_of(total.div_ceil(2), total / 2);
                let (mut min, mut max) = (f64::MAX, -f64::MAX);
                let outliers = args
                    .get(if weighted { 4 } else { 3 })
                    .is_some_and(|&id| self.flag(id));
                let cutoff = 1.5 * (q3 - q1);
                for (x, weight) in samples {
                    if weight <= 0.0 {
                        continue;
                    }
                    if outliers && (x < q1 - cutoff || x > q3 + cutoff) {
                        marks.push(ChartMark::Cross((x, offset)));
                    } else {
                        min = min.min(x);
                        max = max.max(x);
                    }
                }
                [min, q1, median, q3, max]
            }
        };
        marks.extend([
            ChartMark::Box { x: [q1, q3], y },
            ChartMark::Segment([(min, offset), (q1, offset)]),
            ChartMark::Segment([(q3, offset), (max, offset)]),
            ChartMark::Segment([(min, y[0]), (min, y[1])]),
            ChartMark::Segment([(median, y[0]), (median, y[1])]),
            ChartMark::Segment([(max, y[0]), (max, y[1])]),
        ]);
        ChartData::number(median, marks)
    }

    fn stick_or_step(&self, args: &[Id], command: Command) -> Option<ChartData> {
        let &[first, ..] = args else { return None };
        let list = self.list(first)?;
        let points = matches!(list.get(0), Some(Element::Value(Kind::Point, _)));
        if points || args.get(1).is_some_and(|&id| self.c.kind(id) == Kind::List) {
            self.counted.set(Some(list.len()));
        }
        let (rows, style) = if points {
            let rows = list.iter().map(point).collect::<Option<Vec<_>>>()?;
            (rows, &args[1..])
        } else {
            let &second = args.get(1).filter(|&&id| self.c.kind(id) == Kind::List)?;
            (self.xy(first, second, false)?, &args[2..])
        };
        if !self.work.charge(5 * rows.len() as u64) {
            return None;
        }
        let value = rows.iter().map(|&(_, y)| y).sum::<f64>();
        // Stick and step graphs are AlgoBarChart subclasses. Their
        // segment marks do not identify the original labels or heights.
        let labels = rows
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| (BarLabel::read(list, i, x), y))
            .collect();
        let flag = style.first().is_some_and(|&id| self.flag(id));
        let mut marks = Vec::new();
        let part_marks;
        if command == Command::Stick {
            part_marks = 1;
            for &(x, y) in &rows {
                marks.push(ChartMark::Segment([
                    if flag { (0.0, y) } else { (x, 0.0) },
                    (x, y),
                ]));
            }
            marks.extend(
                rows.into_iter()
                    .map(|at| ChartMark::Point { at, open: false }),
            );
        } else {
            let style = style.get(1).and_then(|&id| self.number(id)).unwrap_or(0.0) as i32;
            part_marks = 1 + usize::from(flag);
            for window in rows.windows(2) {
                let [(x, y), (next_x, next_y)] = [window[0], window[1]];
                marks.push(ChartMark::Segment([(x, y), (next_x, y)]));
                if flag {
                    marks.push(ChartMark::Segment([(next_x, y), (next_x, next_y)]));
                }
            }
            // DrawBarGraph.draw needs at least one path to be visible.
            // At a tie the right endpoint is painted over the left one.
            if rows.len() > 1 && matches!(style, -2 | -1 | 2) {
                marks.extend(rows.iter().copied().map(|at| ChartMark::Point {
                    at,
                    open: style == 2,
                }));
            }
            if matches!(style, -2 | 1 | 2) {
                marks.extend(rows.windows(2).map(|w| ChartMark::Point {
                    at: (w[1].0, w[0].1),
                    open: style == -2,
                }));
            }
        }
        let mut data = ChartData::number(if points { value } else { value.abs() }, marks)?;
        data.frequency = Some(FrequencySource::Bars(labels));
        Some(data.with_part_marks(part_marks))
    }
}

fn bar(left: f64, width: f64, height: f64) -> ChartMark {
    if width <= 0.0 {
        ChartMark::Segment([(left, 0.0), (left, height)])
    } else {
        ChartMark::Bar {
            left,
            right: left + width,
            height,
        }
    }
}

fn number(item: Element<'_>) -> Option<f64> {
    match item {
        Element::Value(_, Value::Number(v)) if v.is_finite() => Some(v),
        _ => None,
    }
}

/// The input values and placement of a pie chart frozen at the time of a copy.
pub fn pie_copy_definition(c: &Construction, id: Id) -> Option<String> {
    let pie = c.chart(id)?.pie.as_ref()?;
    let args = c.def(id).list()?;
    let &weights = c.list(args).first()?;
    // Reuse the weights instead of renormalizing the resulting fractions.
    // Zero weights can produce a defined chart whose fractions are all NaN.
    let values = c
        .elements(weights)?
        .iter()
        .filter_map(number)
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let (x, y) = pie.center;
    Some(format!(
        "PieChart({{{values}}}, ({x}, {y}), {})",
        pie.radius
    ))
}

fn point(item: Element<'_>) -> Option<(f64, f64)> {
    match item {
        Element::Value(Kind::Point, Value::Point { x, y }) => Some((x, y)),
        _ => None,
    }
}

/// Pay for copying, sorting and scanning a vector before allocating it.
fn sort_work(work: &IntersectionWork, count: usize) -> bool {
    work.charge((count as u64) * (8 + u64::from(usize::BITS - count.leading_zeros())))
}

fn frequencies<T>(
    list: List<'_>,
    work: &IntersectionWork,
    row: impl Fn(f64, usize, BarLabel) -> T,
) -> Option<Vec<T>> {
    if !sort_work(work, list.len()) {
        return None;
    }
    let mut result = Vec::new();
    if matches!(list.get(0), Some(Element::Text(_))) {
        let mut values = (0..list.len())
            .map(|i| list.text_item(i))
            .collect::<Option<Vec<_>>>()?;
        // Accounting by item count alone misses long common prefixes.
        let comparisons = u64::from(1 + values.len().ilog2());
        if !values
            .iter()
            .all(|text| work.charge((text.as_str().len() as u64).saturating_mul(comparisons)))
        {
            return None;
        }
        values.sort_unstable_by(|a, b| a.as_str().encode_utf16().cmp(b.as_str().encode_utf16()));
        for group in values.chunk_by(|a, b| a == b) {
            result.push(row(
                (result.len() + 1) as f64,
                group.len(),
                BarLabel::Text(group[0].clone()),
            ));
        }
    } else {
        let mut values = list.iter().map(number).collect::<Option<Vec<_>>>()?;
        values.sort_unstable_by(f64::total_cmp);
        for group in values.chunk_by(|a, b| a == b) {
            result.push(row(group[0], group.len(), BarLabel::Number(group[0])));
        }
    }
    Some(result)
}

/// Values of a pie in clockwise order starting at twelve o'clock.
#[derive(Debug)]
pub struct Pie {
    pub center: (f64, f64),
    pub radius: f64,
    pub fractions: Vec<f64>,
}

impl Pie {
    pub fn slice_color(index: usize) -> [u8; 3] {
        const COLORS: [[u8; 3]; 6] = [
            [101, 87, 210],
            [224, 191, 0],
            [59, 180, 166],
            [218, 106, 157],
            [59, 28, 50],
            [255, 140, 112],
        ];
        let tint = 0.6f64.powi((index / COLORS.len()) as i32);
        COLORS[index % COLORS.len()].map(|c| (255.0 * (1.0 - tint) + f64::from(c) * tint) as u8)
    }

    pub fn slices(&self) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
        self.fractions
            .iter()
            .copied()
            .enumerate()
            .scan(-0.25, |start, (index, fraction)| {
                let previous = *start;
                *start += fraction;
                Some((index, previous, fraction))
            })
    }

    fn same(&self, other: &Self) -> bool {
        self.center == other.center
            && self.radius == other.radius
            && self.fractions.len() == other.fractions.len()
            && self
                .fractions
                .iter()
                .zip(&other.fractions)
                .all(|(a, b)| a.to_bits() == b.to_bits())
    }
}

/// Dot density uses distances measured in screen pixels.
#[derive(Debug, PartialEq)]
pub struct DotStack {
    groups: Vec<(f64, usize)>,
    height_scale: f64,
    radius: f64,
}

impl DotStack {
    pub fn radius(&self) -> f64 {
        self.radius
    }

    pub fn dots(&self, xscale: f64, yscale: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
        let radius = self.radius;
        let spacing = 2.0 * radius * xscale.recip();
        self.groups
            .iter()
            .flat_map(|&(x, count)| std::iter::repeat_n(x, count))
            .scan((f64::NEG_INFINITY, 0usize), move |(stack, count), x| {
                if x > *stack + spacing {
                    *stack = x;
                    *count = 0;
                }
                let y = (radius + 2.0 * *count as f64 * radius * self.height_scale) / yscale;
                *count += 1;
                Some((*stack, y))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_plot_coordinates_follow_the_view_and_point_size() {
        let mut c =
            crate::script::load("dots = DotPlot({1, 1.15}, true)\nP = Element(dots, 2)\ny2 = y(P)")
                .unwrap();
        let dots = c.id("dots").unwrap();
        let p = c.id("P").unwrap();
        let y = c.id("y2").unwrap();
        assert_eq!(c.point(p).unwrap().0, 1.0);
        assert!(c.set_view(-4.0, 4.0, -3.0, 3.0, 100.0, 100.0));
        assert_eq!(c.point(p).unwrap().0, 1.15);
        assert!((c.number(y).unwrap() - 0.05).abs() < 1e-12);

        let mut style = c.appearance(dots).clone();
        style.point_size = Some(8);
        c.set_appearance(dots, style).unwrap();
        let at = c.point(p).unwrap();
        assert_eq!(at.0, 1.0);
        assert!((c.number(y).unwrap() - 0.24).abs() < 1e-12);
        assert_eq!(
            c.chart(dots).unwrap().render_marks(100.0, 100.0).nth(1),
            Some(ChartMark::Point { at, open: false })
        );
    }

    #[test]
    fn second_view_density_plot_redraws_after_readers_copy_the_updated_frequencies() {
        let mut c = crate::script::load("m = 1.15\ndots = DotPlot({1, m}, true)").unwrap();
        let dots = c.id("dots").unwrap();
        let second = |c: &mut Construction, scale: f64| {
            c.set_second_view_and_dot_plots(
                Some([-4.0, 4.0, -3.0, 3.0, scale, scale]),
                [(dots, false)].into(),
            );
        };
        let read = |c: &mut Construction, label: &str| {
            crate::script::exec(c, &format!("{label} = Element(dots, 2)"))
                .unwrap()
                .unwrap()
        };
        c.set_density_plot_views(dots, [false, true]);
        second(&mut c, 100.0);
        let before = read(&mut c, "D_1");
        assert_eq!(c.point(before), Some((1.15, 0.05)));
        second(&mut c, 400.0);
        let zoomed = read(&mut c, "D_2");
        assert_eq!(c.point(zoomed), Some((1.15, 0.0125)));

        c.set_number(c.id("m").unwrap(), 1.05).unwrap();
        for reader in [before, zoomed] {
            assert_eq!(c.point(reader), Some((1.05, 1.0)));
        }
        let edited = read(&mut c, "D_3");
        assert_eq!(c.point(edited), Some((1.05, 0.0125)));
        second(&mut c, 100.0);
        let restored = read(&mut c, "D_4");
        assert_eq!(c.point(restored), Some((1.0, 0.15)));
        assert_eq!(c.point(edited), Some((1.05, 0.0125)));
    }

    #[test]
    fn fallback_sampling_view_repositions_dots_without_updating_copied_points() {
        let mut c = crate::script::load("dots = DotPlot({1, 1.05}, true)").unwrap();
        let dots = c.id("dots").unwrap();
        c.set_density_plot_views(dots, [true, false]);
        c.set_locus_view(-4.0, 4.0, -3.0, 3.0, 400.0, 400.0);
        let before = crate::script::exec(&mut c, "P = Element(dots, 2)")
            .unwrap()
            .unwrap();
        assert_eq!(c.point(before), Some((1.05, 0.0125)));
        c.set_locus_view(-4.0, 4.0, -3.0, 3.0, 100.0, 100.0);
        let after = crate::script::exec(&mut c, "Q = Element(dots, 2)")
            .unwrap()
            .unwrap();
        assert_eq!(c.point(before), Some((1.05, 0.0125)));
        assert_eq!(c.point(after), Some((1.0, 0.15)));
    }

    #[test]
    fn weighted_box_plots_require_a_value_list_with_at_least_two_entries() {
        let c = crate::script::load(
            "chart = BoxPlot(0, 1, {5}, {3})\nflagged = BoxPlot(0, 1, {5}, {3}, false)",
        )
        .unwrap();
        for label in ["chart", "flagged"] {
            assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined);
        }
    }

    // CommandsTest:3020: the middle of three values has the quantile 0
    #[test]
    fn normal_quantile_plot_uses_the_inverse_error_function() {
        let c = crate::script::load("l1 = NormalQuantilePlot({2, 3, 4})").unwrap();
        let list = c.elements(c.id("l1").unwrap()).unwrap();
        let point = |k| match list.get(k) {
            Some(crate::expr::Element::Value(_, Value::Point { x, y })) => (x, y),
            _ => panic!("a point at {k}"),
        };
        assert_eq!(point(1), (3.0, 0.0));
        let (_, y) = point(2);
        assert!((y - 0.8193286198336103).abs() < 1e-12, "{y}");
    }
}
