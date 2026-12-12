//! The function inspector (`FunctionInspectorModel`): a table of points
//! with optional derivative, curvature and difference columns, and the
//! properties of the function over an interval.
//!
//! The reference builds hidden algorithms for these values: a symbolic
//! derivative, `AlgoIntegralDefinite`, `AlgoLengthFunction`, `AlgoRoots`
//! and the kernel's extremum finder. This module reads the function
//! through [`Construction::function_value`] and computes the same
//! quantities numerically, within a work budget of the kernel's
//! evaluator, so nothing is added to the construction.
//!
//! What the reference draws with its helper objects in the view (the test
//! point, its lines to the axes, the tangent and the osculating circle on
//! the point tab; the ends of the interval, the graph over it, its integral
//! and the extremes on the interval tab) is described by [`Overlay`], which
//! the view paints over the construction.

// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/view/functioninspector/FunctionInspectorModel.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/util/SpecialNumberFormat.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::workbench::Workbench;
use geo_kernel::kernel::control::NumberRounding;
use geo_kernel::spreadsheet::Address;
use geo_kernel::{expr, Construction, Id, Kind};
use std::cell::RefCell;

/// The most rows the point table shows.
pub const MAX_INSPECTOR_ROWS: usize = 256;
/// Expression work for the point table and its columns.
const MAX_INSPECTOR_WORK: u64 = 65_536;
/// Expression work for the interval properties, computed once per change
/// of the interval or the construction.
pub const MAX_INTERVAL_WORK: u64 = 1_048_576;
/// Function evaluations of one adaptive quadrature.
const MAX_QUADRATURE_SAMPLES: usize = 4_096;
/// Iterations of the extremum search (`ExtremumFinder`).
const MAX_EXTREMUM_ITERATIONS: usize = 200;
/// Cells the root count samples (`AlgoRoots` samples the interval too).
const ROOT_SAMPLES: usize = 512;

/// An extra column of the point table (`FunctionInspectorModel.COL_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Derivative,
    SecondDerivative,
    Curvature,
    /// The difference of the column to its left between a row and the row
    /// above it.
    Difference,
}

impl Column {
    pub const ALL: [Column; 4] = [
        Column::Derivative,
        Column::SecondDerivative,
        Column::Curvature,
        Column::Difference,
    ];

    /// The header of the column (`fncInspector.Derivative` and so on).
    pub fn caption(self) -> &'static str {
        match self {
            Column::Derivative => "Pochodna",
            Column::SecondDerivative => "druga pochodna",
            Column::Curvature => "Krzywizna",
            Column::Difference => "Różnica",
        }
    }
}

/// The rows of the interval tab as (property, value) pairs; `None` is the
/// blank row between groups. `format` writes a number.
pub fn interval_rows(
    report: &IntervalReport,
    format: impl Fn(f64) -> String,
    root_format: impl Fn(f64) -> String,
) -> Vec<Option<(&'static str, String)>> {
    let point = |(x, y): (f64, f64)| format!("({} , {})", format(x), format(y));
    vec![
        Some(("Min", point(report.min))),
        Some(("Max", point(report.max))),
        None,
        Some((
            "Pierwiastek",
            match report.roots {
                Roots::None => "Brak pierwiastków".to_owned(),
                // `kernel.format(root, defaultTemplate)`
                Roots::One(x) => root_format(x),
                Roots::Many => "Pierwiastek wielokrotny".to_owned(),
            },
        )),
        None,
        Some(("Całka", format(report.integral))),
        Some(("Pole", format(report.area))),
        Some(("Średnia", format(report.mean))),
        Some(("Długość", format(report.length))),
    ]
}

/// How many roots the interval holds (`updateIntervalTable`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Roots {
    None,
    One(f64),
    Many,
}

/// The properties of the interval tab, in the order of the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntervalReport {
    pub min: (f64, f64),
    pub max: (f64, f64),
    pub roots: Roots,
    pub integral: f64,
    pub area: f64,
    pub mean: f64,
    pub length: f64,
}

#[derive(Clone, Debug)]
struct InspectorRows {
    object: Id,
    version: u64,
    interval: [u64; 3],
    values: Vec<(f64, f64)>,
}

#[derive(Clone, Debug)]
struct CachedReport {
    object: Id,
    version: u64,
    interval: [u64; 2],
    report: Option<IntervalReport>,
}

/// The tabs of the inspector, the interval tab first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Interval,
    Points,
}

/// The most samples of the graph over the interval.
pub const MAX_GRAPH_SAMPLES: usize = 512;

/// What a point of the inspector's drawing marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The test point of the point tab (size 4).
    Test,
    /// A point of the table (`pts`, dark grey, size 3).
    Table,
    /// An end of the interval (`lowPoint`, `highPoint`, size 4).
    End,
    /// The minimum or the maximum over the interval (a filled diamond).
    Extremum,
}

/// What the inspector draws in the view, in world coordinates
/// (`defineDisplayGeos`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    pub points: Vec<(f64, f64, Mark)>,
    /// The short-dashed lines from the test point to the axes
    /// (`xSegment`, `ySegment`).
    pub dashed: Vec<[(f64, f64); 2]>,
    /// The tangent at the test point, `a x + b y + c = 0`.
    pub tangent: Option<[f64; 3]>,
    /// The osculating circle at the test point: centre and radius.
    pub circle: Option<((f64, f64), f64)>,
    /// The interval whose graph is drawn thicker (`functionInterval`) and
    /// whose integral is shaded (`integralGeo`).
    pub interval: Option<(f64, f64)>,
}

use crate::properties::{DECIMAL_PLACES, SIGNIFICANT_FIGURES};

/// `RoundingOptions.roundingMenuLookup`.
fn rounding_menu_lookup(index: usize) -> Option<u32> {
    if index < DECIMAL_PLACES.len() {
        return Some(DECIMAL_PLACES[index]);
    }
    SIGNIFICANT_FIGURES
        .get(index.checked_sub(DECIMAL_PLACES.len() + 1)?)
        .copied()
}

/// The captions of the rounding menu, the separator as `None`.
pub fn rounding_menu() -> Vec<Option<String>> {
    let decimals = DECIMAL_PLACES.iter().map(|&d| {
        Some(match d {
            1 => "1 miejsce po przecinku".to_owned(),
            2..=4 => format!("{d} miejsca po przecinku"),
            _ => format!("{d} miejsc po przecinku"),
        })
    });
    let figures = SIGNIFICANT_FIGURES.iter().map(|&f| {
        Some(match f {
            3 => "3 cyfry znaczące".to_owned(),
            _ => format!("{f} cyfr znaczących"),
        })
    });
    decimals.chain([None]).chain(figures).collect()
}

#[derive(Clone, Debug)]
pub struct Inspector {
    pub label: String,
    pub tab: Tab,
    /// The low and high ends of the interval and the step of the table.
    pub interval: [f64; 3],
    /// The extra columns of the point table, in the order they were added.
    pub columns: Vec<Column>,
    /// The abscissa of the test point (`start`).
    pub start: f64,
    /// What the point tab draws besides the test point: the table's
    /// points, the lines to the axes, the tangent and the osculating
    /// circle (`btnTable`, `btnXYSegments`, `btnTangent`, `btnOscCircle`;
    /// only the lines are on at first).
    pub show_table: bool,
    pub show_lines: bool,
    pub show_tangent: bool,
    pub show_circle: bool,
    /// How the tables write numbers (`SpecialNumberFormat`: 4 decimals at
    /// first).
    pub rounding: NumberRounding,
    cached: RefCell<Option<InspectorRows>>,
    report: RefCell<Option<CachedReport>>,
}

impl Inspector {
    pub fn new(label: String, interval: [f64; 3]) -> Self {
        Self {
            label,
            tab: Tab::default(),
            start: (interval[0] + interval[1]) / 2.0,
            interval,
            columns: Vec::new(),
            show_table: false,
            show_lines: true,
            show_tangent: false,
            show_circle: false,
            rounding: NumberRounding::Decimals(4),
            cached: RefCell::default(),
            report: RefCell::default(),
        }
    }

    fn function(&self, c: &Construction) -> Option<Id> {
        c.id(&self.label).filter(|&id| c.kind(id) == Kind::Function)
    }

    pub fn rows(&self, wb: &Workbench, min: f64, max: f64, step: f64) -> Vec<(f64, f64)> {
        let c = wb.construction();
        let Some(id) = self.function(c) else {
            return Vec::new();
        };
        if !(min.is_finite() && max.is_finite() && step.is_finite() && min <= max && step > 0.0) {
            return Vec::new();
        }
        let interval = [min, max, step].map(f64::to_bits);
        let version = wb.version();
        let mut cached = self.cached.borrow_mut();
        if let Some(rows) = cached.as_ref().filter(|rows| {
            rows.object == id && rows.version == version && rows.interval == interval
        }) {
            return rows.values.clone();
        }
        let start = expr::work_done();
        let values = expr::with_evaluation_budget(MAX_INSPECTOR_WORK, || {
            let mut values = Vec::new();
            for index in 0..MAX_INSPECTOR_ROWS {
                let x = min + index as f64 * step;
                // The final multiply/add can round one representable number
                // past the endpoint. Keep the endpoint once.
                if x > max.next_up() || !x.is_finite() {
                    break;
                }
                let x = x.min(max);
                let y = c.function_value(id, x).unwrap_or(f64::NAN);
                values.push((x, y));
                if x == max || expr::work_done() - start >= MAX_INSPECTOR_WORK {
                    break;
                }
            }
            values
        });
        *cached = Some(InspectorRows {
            object: id,
            version,
            interval,
            values: values.clone(),
        });
        values
    }

    /// The values of the extra columns for `rows`, one vector per column
    /// (`updateExtraColumns`). An undefined cell is NaN; the first cell of
    /// a difference column is NaN.
    pub fn column_values(&self, wb: &Workbench, rows: &[(f64, f64)]) -> Vec<Vec<f64>> {
        let c = wb.construction();
        let Some(id) = self.function(c) else {
            return vec![Vec::new(); self.columns.len()];
        };
        let f = |x: f64| c.function_value(id, x).unwrap_or(f64::NAN);
        expr::with_evaluation_budget(MAX_INSPECTOR_WORK, || {
            let mut out: Vec<Vec<f64>> = Vec::with_capacity(self.columns.len());
            for &column in &self.columns {
                let values = match column {
                    Column::Derivative => rows.iter().map(|&(x, _)| derivative(&f, x)).collect(),
                    Column::SecondDerivative => rows
                        .iter()
                        .map(|&(x, _)| second_derivative(&f, x))
                        .collect(),
                    Column::Curvature => rows.iter().map(|&(x, _)| curvature(&f, x)).collect(),
                    Column::Difference => {
                        let left: Vec<f64> = match out.last() {
                            Some(previous) => previous.clone(),
                            None => rows.iter().map(|&(_, y)| y).collect(),
                        };
                        let mut values = Vec::with_capacity(left.len());
                        values.extend(left.first().map(|_| f64::NAN));
                        values.extend(left.windows(2).map(|pair| pair[1] - pair[0]));
                        values
                    }
                };
                out.push(values);
            }
            out
        })
    }

    /// The rows of the point tab (`updateXYTable`): the test point alone,
    /// or with the table shown nine rows from four steps before it.
    pub fn point_rows(&self, wb: &Workbench) -> Vec<(f64, f64)> {
        let [_, _, step] = self.interval;
        let x = self.start;
        if self.show_table {
            self.rows(wb, x - step * 4.0, x + step * 4.0, step)
        } else {
            self.rows(wb, x, x, step)
        }
    }

    /// A number as the tables write it (`format`): with the decimals or
    /// the significant figures of [`Inspector::rounding`].
    pub fn format(&self, value: f64) -> String {
        self.rounding.text(value)
    }

    /// Chooses the item `index` of the rounding menu
    /// (`FunctionInspectorModel.applyDecimalPlaces`): the decimals of the
    /// first eight items, else the significant figures that
    /// `RoundingOptions.roundingMenuLookup` gives the item, which reads the
    /// ninth item, 15 decimals, as 15 significant figures. `None` for an
    /// index past the menu or on its separator.
    pub fn choose_rounding(&mut self, index: usize) -> Option<NumberRounding> {
        let digits = rounding_menu_lookup(index)?;
        self.rounding = if index < 8 {
            NumberRounding::Decimals(digits)
        } else {
            NumberRounding::SignificantFigures(digits)
        };
        Some(self.rounding)
    }

    /// The menu item that shows [`Inspector::rounding`] as chosen
    /// (`SpecialNumberFormat.updateMenuDecimalPlaces`), if any.
    pub fn chosen_rounding(&self) -> Option<usize> {
        match self.rounding {
            NumberRounding::Decimals(d) => DECIMAL_PLACES.iter().position(|&p| p == d),
            NumberRounding::SignificantFigures(f) => SIGNIFICANT_FIGURES
                .iter()
                .position(|&p| p == f)
                .map(|i| i + DECIMAL_PLACES.len() + 1),
        }
    }

    /// What the inspector draws in the view for its tab (`updateGeos`,
    /// `updatePoints`). Nothing for a function that is gone.
    pub fn overlay(&self, wb: &Workbench) -> Overlay {
        let c = wb.construction();
        let Some(id) = self.function(c) else {
            return Overlay::default();
        };
        let f = |x: f64| c.function_value(id, x).unwrap_or(f64::NAN);
        let finite = |(x, y): (f64, f64)| x.is_finite() && y.is_finite();
        let mut overlay = Overlay::default();
        if self.tab == Tab::Points && self.show_table {
            overlay.points.extend(
                self.point_rows(wb)
                    .into_iter()
                    .filter(|&p| finite(p))
                    .map(|(x, y)| (x, y, Mark::Table)),
            );
        }
        match self.tab {
            Tab::Points => expr::with_evaluation_budget(MAX_INSPECTOR_WORK, || {
                let x = self.start;
                let test = (x, f(x));
                if !finite(test) {
                    return;
                }
                let (x, y) = test;
                overlay.points.push((x, y, Mark::Test));
                if self.show_lines {
                    overlay.dashed = vec![[test, (x, 0.0)], [test, (0.0, y)]];
                }
                let slope = derivative(&f, x);
                if self.show_tangent && slope.is_finite() {
                    // `AlgoTangentFunctionPoint`: y − f(x) = f'(x)(t − x)
                    overlay.tangent = Some([slope, -1.0, y - slope * x]);
                }
                if self.show_circle {
                    // `AlgoOsculatingCircle`: the centre on the normal at
                    // the radius of curvature
                    let bend = second_derivative(&f, x);
                    let rise = 1.0 + slope * slope;
                    let center = (x - slope * rise / bend, y + rise / bend);
                    let radius = rise.powf(1.5) / bend.abs();
                    if bend != 0.0 && finite(center) && radius.is_finite() {
                        overlay.circle = Some((center, radius));
                    }
                }
            }),
            Tab::Interval => {
                let [low, high, _] = self.interval;
                expr::with_evaluation_budget(MAX_INSPECTOR_WORK, || {
                    for x in [low, high] {
                        let point = (x, f(x));
                        if finite(point) {
                            overlay.points.push((point.0, point.1, Mark::End));
                        }
                    }
                });
                overlay.interval = self.overlay_interval();
                if let Some(report) = self.interval_report(wb) {
                    for (x, y) in [report.min, report.max] {
                        if finite((x, y)) {
                            overlay.points.push((x, y, Mark::Extremum));
                        }
                    }
                }
            }
        }
        overlay
    }

    /// The graph over the interval (`functionInterval`), at `samples`
    /// evenly spaced abscissae (at most [`MAX_GRAPH_SAMPLES`]); an undefined
    /// value is NaN.
    pub fn interval_graph(&self, wb: &Workbench, samples: usize) -> Vec<(f64, f64)> {
        let c = wb.construction();
        let (Some(id), Some((low, high))) = (self.function(c), self.overlay_interval()) else {
            return Vec::new();
        };
        let n = samples.clamp(2, MAX_GRAPH_SAMPLES);
        let f = |x: f64| c.function_value(id, x).unwrap_or(f64::NAN);
        expr::with_evaluation_budget(MAX_INSPECTOR_WORK, || {
            (0..n)
                .map(|i| {
                    let x = low + (high - low) * i as f64 / (n - 1) as f64;
                    (x, f(x))
                })
                .collect()
        })
    }

    fn overlay_interval(&self) -> Option<(f64, f64)> {
        let [low, high, _] = self.interval;
        (self.tab == Tab::Interval && low.is_finite() && high.is_finite())
            .then(|| (low.min(high), low.max(high)))
    }

    /// The cells a copy of the open tab writes to the spreadsheet
    /// (`copyPointsToSpreadsheet`, `copyIntervalsToSpreadsheet`), in the
    /// columns after the last one in use: the point tab's column names
    /// over their values, or the interval tab's properties beside their
    /// values (a point's two coordinates in two columns). Each cell is its
    /// address and the input a user would type.
    pub fn spreadsheet_copy(&self, wb: &Workbench) -> Vec<(Address, String)> {
        let c = wb.construction();
        let first = c
            .spreadsheet_cells()
            .map(|(address, _)| address.column)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let number = |v: f64| {
            if v.is_finite() {
                format!("{v}")
            } else {
                "=?".to_owned()
            }
        };
        // a heading is a text cell (`new GeoText`), so it goes in quotes
        let text = |s: &str| format!("\"{s}\"");
        let mut cells = Vec::new();
        let mut put = |column: u16, row: usize, input: String| {
            if let Some(address) = u16::try_from(row + 1)
                .ok()
                .and_then(|row| Address::new(column, row))
            {
                cells.push((address, input));
            }
        };
        match self.tab {
            Tab::Points => {
                let rows = self.point_rows(wb);
                let extra = self.column_values(wb, &rows);
                let mut columns: Vec<(String, Vec<f64>)> = vec![
                    ("x".into(), rows.iter().map(|r| r.0).collect()),
                    ("y(x)".into(), rows.iter().map(|r| r.1).collect()),
                ];
                for (column, values) in self.columns.iter().zip(extra) {
                    columns.push((column.caption().into(), values));
                }
                for (offset, (name, values)) in columns.into_iter().enumerate() {
                    let Some(column) = u16::try_from(offset)
                        .ok()
                        .and_then(|o| first.checked_add(o))
                    else {
                        break;
                    };
                    put(column, 0, text(&name));
                    for (row, value) in values.into_iter().enumerate() {
                        // the empty first difference stays empty
                        if !value.is_nan() || offset < 2 {
                            put(column, row + 1, number(value));
                        }
                    }
                }
            }
            Tab::Interval => {
                let Some(report) = self.interval_report(wb) else {
                    return cells;
                };
                let rows: [(Option<&str>, Vec<f64>); 9] = [
                    (Some("Min"), vec![report.min.0, report.min.1]),
                    (Some("Max"), vec![report.max.0, report.max.1]),
                    (None, Vec::new()),
                    (
                        Some("Pierwiastek"),
                        match report.roots {
                            Roots::One(x) => vec![x],
                            Roots::None | Roots::Many => Vec::new(),
                        },
                    ),
                    (None, Vec::new()),
                    (Some("Całka"), vec![report.integral]),
                    (Some("Pole"), vec![report.area]),
                    (Some("Średnia"), vec![report.mean]),
                    (Some("Długość"), vec![report.length]),
                ];
                for (row, (property, values)) in rows.into_iter().enumerate() {
                    if let Some(property) = property {
                        put(first, row, text(property));
                    }
                    for (k, value) in values.into_iter().enumerate() {
                        if let Some(column) =
                            first.checked_add(1).and_then(|c| c.checked_add(k as u16))
                        {
                            put(column, row, number(value));
                        }
                    }
                }
            }
        }
        cells
    }

    /// Writes [`Inspector::spreadsheet_copy`] to the spreadsheet as the
    /// reference does, without an undo checkpoint of its own.
    pub fn copy_to_spreadsheet(&self, wb: &mut Workbench) -> Result<(), String> {
        let lines: Vec<String> = self
            .spreadsheet_copy(wb)
            .iter()
            .map(|(address, input)| geo_kernel::spreadsheet::edit_line(*address, input))
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        wb.without_checkpoint(|wb| wb.run_lines(&lines))
    }

    /// The interval tab (`updateIntervalTable`) for the low and high ends
    /// of [`Inspector::interval`], or `None` when the function or an end is
    /// undefined. It is kept until the interval or the construction
    /// changes.
    pub fn interval_report(&self, wb: &Workbench) -> Option<IntervalReport> {
        let c = wb.construction();
        let id = self.function(c)?;
        let [low, high, _] = self.interval;
        let key = [low.to_bits(), high.to_bits()];
        let version = wb.version();
        let mut cached = self.report.borrow_mut();
        if let Some(entry) = cached
            .as_ref()
            .filter(|e| e.object == id && e.version == version && e.interval == key)
        {
            return entry.report;
        }
        let f = |x: f64| c.function_value(id, x).unwrap_or(f64::NAN);
        let report = expr::with_evaluation_budget(MAX_INTERVAL_WORK, || interval(&f, low, high));
        *cached = Some(CachedReport {
            object: id,
            version,
            interval: key,
            report,
        });
        report
    }
}

/// The properties over `[low, high]`, in either order of the ends.
fn interval(f: &impl Fn(f64) -> f64, low: f64, high: f64) -> Option<IntervalReport> {
    let (x_min, x_max) = if low <= high {
        (low, high)
    } else {
        (high, low)
    };
    if !(x_min.is_finite() && x_max.is_finite()) || x_min == x_max {
        return None;
    }
    let (y1, y2) = (f(x_min), f(x_max));
    if !(y1.is_finite() && y2.is_finite()) {
        return None;
    }
    // the endpoint where the function is lower and the one where it is
    // higher, then the extremum finder inside, as the reference does
    let ((min_x, min_y), (max_x, max_y)) = if y1 < y2 {
        ((x_min, y1), (x_max, y2))
    } else {
        ((x_max, y2), (x_min, y1))
    };
    let inner_min = minimum(f, x_min, x_max);
    let inner_max = minimum(&|x| -f(x), x_min, x_max);
    let mut min = (inner_min, f(inner_min));
    let mut max = (inner_max, f(inner_max));
    // `if (yMin < yMinInt)` and `if (yMax > yMaxInt)`
    if min_y < min.1 {
        min = (min_x, min_y);
    }
    if max_y > max.1 {
        max = (max_x, max_y);
    }
    let integral = integrate(f, x_min, x_max);
    let area = integrate(&|x| f(x).abs(), x_min, x_max);
    let length = integrate(&|x| derivative(f, x).hypot(1.0), x_min, x_max);
    Some(IntervalReport {
        min,
        max,
        roots: roots(f, x_min, x_max),
        integral,
        area,
        mean: integral / (x_max - x_min),
        length,
    })
}

/// A five-point central difference.
fn derivative(f: &impl Fn(f64) -> f64, x: f64) -> f64 {
    let h = 1e-3 * x.abs().max(1.0);
    (f(x - 2.0 * h) - 8.0 * f(x - h) + 8.0 * f(x + h) - f(x + 2.0 * h)) / (12.0 * h)
}

fn second_derivative(f: &impl Fn(f64) -> f64, x: f64) -> f64 {
    let h = 1e-2 * x.abs().max(1.0);
    (-f(x - 2.0 * h) + 16.0 * f(x - h) - 30.0 * f(x) + 16.0 * f(x + h) - f(x + 2.0 * h))
        / (12.0 * h * h)
}

/// The curvature of the graph at `x` (`AlgoCurvature` for a function).
fn curvature(f: &impl Fn(f64) -> f64, x: f64) -> f64 {
    let d1 = derivative(f, x);
    second_derivative(f, x) / (1.0 + d1 * d1).powf(1.5)
}

/// Five-point Gauss–Legendre on `[a, b]`.
fn gauss(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    const NODES: [(f64, f64); 5] = [
        (0.0, 0.568_888_888_888_888_9),
        (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
        (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let (mid, half) = ((a + b) / 2.0, (b - a) / 2.0);
    half * NODES
        .iter()
        .map(|&(t, w)| w * f(mid + half * t))
        .sum::<f64>()
}

/// Adaptive Gauss–Legendre quadrature: a cell is split until its two
/// halves agree with it, within [`MAX_QUADRATURE_SAMPLES`] evaluations.
/// NaN when a sample is undefined or the samples run out.
fn integrate(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let mut samples = 5;
    let mut total = 0.0;
    // cells waiting to be refined, with their estimate
    let mut stack = vec![(a, b, gauss(f, a, b), 0u32)];
    while let Some((lo, hi, whole, depth)) = stack.pop() {
        if !whole.is_finite() {
            return f64::NAN;
        }
        let mid = (lo + hi) / 2.0;
        let (left, right) = (gauss(f, lo, mid), gauss(f, mid, hi));
        samples += 10;
        if samples > MAX_QUADRATURE_SAMPLES {
            return f64::NAN;
        }
        let both = left + right;
        if (both - whole).abs() <= 1e-12 * both.abs().max(1.0) || depth >= 30 {
            total += both;
        } else {
            stack.push((lo, mid, left, depth + 1));
            stack.push((mid, hi, right, depth + 1));
        }
    }
    total
}

/// The abscissa of a minimum in `[a, b]` by Brent's method (golden
/// section with parabolic steps), with the reference's tolerance of
/// `5e-8` (`ExtremumFinder.findMinimum`).
fn minimum(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    const GOLDEN: f64 = 0.381_966_011_250_105_1;
    const TOLERANCE: f64 = 5e-8;
    let (mut a, mut b) = (a, b);
    let mut x = a + GOLDEN * (b - a);
    let (mut w, mut v) = (x, x);
    let mut fx = f(x);
    let (mut fw, mut fv) = (fx, fx);
    let (mut d, mut e) = (0.0_f64, 0.0_f64);
    for _ in 0..MAX_EXTREMUM_ITERATIONS {
        let m = (a + b) / 2.0;
        let tol = f64::EPSILON.sqrt() * x.abs() + TOLERANCE / 3.0;
        if (x - m).abs() <= 2.0 * tol - (b - a) / 2.0 || !fx.is_finite() {
            break;
        }
        let mut golden = true;
        if e.abs() > tol {
            let r = (x - w) * (fx - fv);
            let mut q = (x - v) * (fx - fw);
            let mut p = (x - v) * q - (x - w) * r;
            q = 2.0 * (q - r);
            if q > 0.0 {
                p = -p;
            }
            q = q.abs();
            if p.abs() < (0.5 * q * e).abs() && p > q * (a - x) && p < q * (b - x) {
                e = d;
                d = p / q;
                let u = x + d;
                if u - a < 2.0 * tol || b - u < 2.0 * tol {
                    d = if x < m { tol } else { -tol };
                }
                golden = false;
            }
        }
        if golden {
            e = if x < m { b - x } else { a - x };
            d = GOLDEN * e;
        }
        let u = if d.abs() >= tol {
            x + d
        } else if d > 0.0 {
            x + tol
        } else {
            x - tol
        };
        let fu = f(u);
        if fu <= fx {
            if u < x {
                b = x;
            } else {
                a = x;
            }
            (v, fv, w, fw, x, fx) = (w, fw, x, fx, u, fu);
        } else {
            if u < x {
                a = u;
            } else {
                b = u;
            }
            if fu <= fw || w == x {
                (v, fv, w, fw) = (w, fw, u, fu);
            } else if fu <= fv || v == x || v == w {
                (v, fv) = (u, fu);
            }
        }
    }
    x
}

/// Counts the roots in `[a, b]`: the sign changes and zeros of a sampled
/// grid, and the touching zeros where a local minimum of `|f|` reaches
/// zero. Only the first root is refined.
fn roots(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> Roots {
    let width = (b - a) / ROOT_SAMPLES as f64;
    let at = |i: usize| {
        if i == ROOT_SAMPLES {
            b
        } else {
            a + i as f64 * width
        }
    };
    let mut found: Option<f64> = None;
    let mut count = 0usize;
    let mut note = |x: f64, count: &mut usize| {
        if found.is_none_or(|first| (x - first).abs() > 1e-8 * first.abs().max(1.0)) {
            *count += 1;
            found.get_or_insert(x);
        }
    };
    let (mut x0, mut y0) = (a, f(a));
    let mut before = f64::NAN;
    for i in 1..=ROOT_SAMPLES {
        let (x1, y1) = (at(i), f(at(i)));
        if y0 == 0.0 {
            note(x0, &mut count);
        } else if y0.is_finite() && y1.is_finite() && y0.signum() != y1.signum() && y1 != 0.0 {
            note(bisect(f, x0, x1, y0), &mut count);
        } else if before.is_finite()
            && y1.is_finite()
            && y0.abs() < before.abs()
            && y0.abs() < y1.abs()
            && y0.signum() == y1.signum()
        {
            // a local minimum of |f| between the neighbours
            let x = minimum(&|x| f(x).abs(), at(i - 2), x1);
            if f(x).abs() < 1e-10 {
                note(x, &mut count);
            }
        }
        if count > 1 {
            return Roots::Many;
        }
        (before, x0, y0) = (y0, x1, y1);
    }
    if y0 == 0.0 {
        note(x0, &mut count);
    }
    match (count, found) {
        (0, _) | (_, None) => Roots::None,
        (1, Some(x)) => Roots::One(x),
        _ => Roots::Many,
    }
}

fn bisect(f: &impl Fn(f64) -> f64, mut lo: f64, mut hi: f64, mut f_lo: f64) -> f64 {
    for _ in 0..100 {
        let mid = (lo + hi) / 2.0;
        if mid <= lo || mid >= hi {
            break;
        }
        let f_mid = f(mid);
        if f_mid == 0.0 {
            return mid;
        }
        if f_mid.signum() == f_lo.signum() {
            (lo, f_lo) = (mid, f_mid);
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workbench(script: &str) -> Workbench {
        let mut wb = Workbench::default();
        wb.load_script(script).unwrap();
        wb
    }

    #[test]
    fn the_point_tab_draws_the_test_point_its_lines_tangent_and_circle() {
        let wb = workbench("f(x) = x^2");
        let mut inspector = Inspector::new("f".into(), [-1.0, 3.0, 0.25]);
        assert_eq!(inspector.start, 1.0);
        inspector.tab = Tab::Points;
        let overlay = inspector.overlay(&wb);
        assert_eq!(overlay.points, [(1.0, 1.0, Mark::Test)]);
        assert_eq!(
            overlay.dashed,
            [[(1.0, 1.0), (1.0, 0.0)], [(1.0, 1.0), (0.0, 1.0)]]
        );
        assert_eq!((overlay.tangent, overlay.circle), (None, None));
        assert_eq!(inspector.point_rows(&wb), [(1.0, 1.0)]);

        inspector.show_lines = false;
        inspector.show_tangent = true;
        inspector.show_circle = true;
        inspector.show_table = true;
        let overlay = inspector.overlay(&wb);
        assert!(overlay.dashed.is_empty());
        let [a, b, c] = overlay.tangent.unwrap();
        assert!(close(a, 2.0) && b == -1.0 && close(c, -1.0), "{a} {b} {c}");
        // the centre of curvature of x² at 1: (1 − 2·5/2, 1 + 5/2)
        let ((cx, cy), r) = overlay.circle.unwrap();
        assert!(close(cx, -4.0) && close(cy, 3.5), "{cx} {cy}");
        assert!(close(r, 5f64.powf(1.5) / 2.0), "{r}");
        let table: Vec<_> = overlay
            .points
            .iter()
            .filter(|p| p.2 == Mark::Table)
            .map(|p| p.0)
            .collect();
        assert_eq!(table, [0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0]);
        assert_eq!(inspector.point_rows(&wb).len(), 9);
    }

    #[test]
    fn the_interval_tab_draws_its_ends_and_extremes() {
        let wb = workbench("f(x) = x^2 - 1");
        let inspector = Inspector::new("f".into(), [-1.0, 2.0, 0.25]);
        let overlay = inspector.overlay(&wb);
        assert_eq!(overlay.interval, Some((-1.0, 2.0)));
        let ends: Vec<_> = overlay.points.iter().filter(|p| p.2 == Mark::End).collect();
        assert_eq!(ends, [&(-1.0, 0.0, Mark::End), &(2.0, 3.0, Mark::End)]);
        let extremes: Vec<_> = overlay
            .points
            .iter()
            .filter(|p| p.2 == Mark::Extremum)
            .collect();
        assert_eq!(extremes.len(), 2);
        assert!(close(extremes[0].0, 0.0) && close(extremes[0].1, -1.0));
        assert_eq!((extremes[1].0, extremes[1].1), (2.0, 3.0));
        let graph = inspector.interval_graph(&wb, 4);
        assert_eq!(graph, [(-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (2.0, 3.0)]);
        assert_eq!(
            inspector.interval_graph(&wb, 100_000).len(),
            MAX_GRAPH_SAMPLES
        );
        // a function that is gone draws nothing
        let gone = Inspector::new("g".into(), [-1.0, 2.0, 0.25]);
        assert_eq!(gone.overlay(&wb), Overlay::default());
    }

    #[test]
    fn the_rounding_menu_chooses_decimals_then_figures() {
        let mut inspector = Inspector::new("f".into(), [0.0, 1.0, 0.25]);
        assert_eq!(inspector.format(2.0 / 3.0), "0.6667");
        assert_eq!(inspector.chosen_rounding(), Some(4));
        assert_eq!(
            inspector.choose_rounding(1),
            Some(NumberRounding::Decimals(1))
        );
        assert_eq!(inspector.format(2.0 / 3.0), "0.7");
        // the ninth item reads its 15 as significant figures, as
        // `applyDecimalPlaces` does
        assert_eq!(
            inspector.choose_rounding(8),
            Some(NumberRounding::SignificantFigures(15))
        );
        assert_eq!(inspector.choose_rounding(9), None);
        assert_eq!(
            inspector.choose_rounding(10),
            Some(NumberRounding::SignificantFigures(3))
        );
        assert_eq!(inspector.format(2.0 / 3.0), "0.667");
        assert_eq!(inspector.chosen_rounding(), Some(10));
        assert_eq!(inspector.choose_rounding(14), None);
        let menu = rounding_menu();
        assert_eq!(menu.len(), 14);
        assert_eq!(menu[9], None);
    }

    #[test]
    fn a_copy_fills_the_columns_after_the_last_used_one() {
        let mut wb = workbench("f(x) = x^2 - 1\nB2 = 7");
        let mut inspector = Inspector::new("f".into(), [0.0, 3.0, 1.0]);
        let interval = inspector.spreadsheet_copy(&wb);
        let at = |cells: &[(Address, String)], label: &str| {
            cells
                .iter()
                .find(|(a, _)| a.label() == label)
                .map(|(_, input)| input.clone())
        };
        assert_eq!(at(&interval, "C1").as_deref(), Some("\"Min\""));
        assert_eq!(at(&interval, "D2").as_deref(), Some("3"));
        assert_eq!(at(&interval, "E2").as_deref(), Some("8"));
        assert_eq!(at(&interval, "C4").as_deref(), Some("\"Pierwiastek\""));
        assert_eq!(at(&interval, "C3"), None);
        assert_eq!(at(&interval, "D6").as_deref(), Some("6"));

        inspector.tab = Tab::Points;
        inspector.start = 1.0;
        inspector.show_table = true;
        inspector.columns.push(Column::Difference);
        let points = inspector.spreadsheet_copy(&wb);
        assert_eq!(at(&points, "C1").as_deref(), Some("\"x\""));
        assert_eq!(at(&points, "D1").as_deref(), Some("\"y(x)\""));
        assert_eq!(at(&points, "E1").as_deref(), Some("\"Różnica\""));
        assert_eq!(at(&points, "C2").as_deref(), Some("-3"));
        assert_eq!(at(&points, "D2").as_deref(), Some("8"));
        // the first difference stays empty
        assert_eq!(at(&points, "E2"), None);
        assert_eq!(at(&points, "E3").as_deref(), Some("-5"));
        assert_eq!(points.len(), 3 + 9 * 3 - 1);
        for (address, input) in &points {
            wb.edit_spreadsheet_cell(*address, input).unwrap();
        }
        let c = wb.construction();
        assert!(c.id("C2").is_some() && c.id("E10").is_some());
        // a heading is a text, not a typed `x`
        assert_eq!(c.text(c.id("C1").unwrap()), Some("x"));
    }

    #[test]
    fn a_copy_stores_no_step_of_its_own() {
        let mut wb = workbench("f(x) = x^2 - 1");
        let inspector = Inspector::new("f".into(), [0.0, 3.0, 1.0]);
        inspector.copy_to_spreadsheet(&mut wb).unwrap();
        assert_eq!(wb.undo_depth().0, 0);
        let c = wb.construction();
        let min = c.id("A1").unwrap();
        assert_eq!(c.text(min), Some("Min"));
        assert_eq!(c.value(c.id("B2").unwrap()), geo_kernel::Value::Number(3.0));
        // the next step takes it back with it
        wb.run_lines(&["g(x) = 2x".into()]).unwrap();
        wb.undo();
        assert!(wb.construction().id("A1").is_none());
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * b.abs().max(1.0)
    }

    #[test]
    fn the_interval_report_of_a_parabola() {
        let f = |x: f64| x * x - 1.0;
        let r = interval(&f, -2.0, 3.0).unwrap();
        assert!(close(r.min.0, 0.0) && close(r.min.1, -1.0), "{:?}", r.min);
        assert_eq!(r.max, (3.0, 8.0));
        assert_eq!(r.roots, Roots::Many);
        // ∫ x² − 1 from −2 to 3 = 35/3 − 5
        assert!(close(r.integral, 35.0 / 3.0 - 5.0));
        // |x² − 1| splits at −1 and 1: 4/3 + 4/3 + 20/3
        assert!(close(r.area, 28.0 / 3.0), "{}", r.area);
        assert!(close(r.mean, (35.0 / 3.0 - 5.0) / 5.0));
        // the arc length of x² from −2 to 3
        let arc = |t: f64| (t * (1.0 + t * t).sqrt() + t.asinh()) / 2.0;
        assert!(
            close(r.length, (arc(6.0) - arc(-4.0)) / 2.0),
            "{}",
            r.length
        );
    }

    #[test]
    fn roots_are_counted_in_the_interval() {
        let f = |x: f64| x * x - 1.0;
        assert_eq!(roots(&f, 2.0, 3.0), Roots::None);
        let Roots::One(x) = roots(&f, 0.0, 3.0) else {
            panic!("one root")
        };
        assert!(close(x, 1.0));
        // a touching zero
        let g = |x: f64| (x - 0.3) * (x - 0.3);
        let Roots::One(x) = roots(&g, -1.0, 2.0) else {
            panic!("a double root")
        };
        assert!((x - 0.3).abs() < 1e-4);
        // a zero at an endpoint counts once
        assert_eq!(roots(&f, 1.0, 3.0), Roots::One(1.0));
    }

    #[test]
    fn the_extremes_fall_back_to_the_endpoints() {
        let f = |x: f64| 2.0 * x;
        let r = interval(&f, 1.0, -1.0).unwrap();
        assert_eq!(r.min, (-1.0, -2.0));
        assert_eq!(r.max, (1.0, 2.0));
        assert_eq!(r.roots, Roots::One(0.0));
        assert!(close(r.integral, 0.0) && close(r.area, 2.0));
        assert!(interval(&f, 1.0, 1.0).is_none());
        assert!(interval(&|_| f64::NAN, 0.0, 1.0).is_none());
    }

    #[test]
    fn derivative_columns() {
        let f = |x: f64| x * x * x;
        assert!(close(derivative(&f, 2.0), 12.0));
        assert!(close(second_derivative(&f, 2.0), 12.0));
        // y = x² has curvature 2 / (1 + 4x²)^(3/2)
        let g = |x: f64| x * x;
        assert!(close(curvature(&g, 0.5), 2.0 / 2f64.powf(1.5)));
    }
}
