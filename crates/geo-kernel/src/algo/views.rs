//! The second graphics view: its window, and which loci it shows.

use std::collections::BTreeMap;

use super::{Construction, Def, Id};
use crate::algo::measure::MeasureDef;
use crate::algo::point::{parse_view_corner, PointDef};
use crate::algo::vector::VectorDef;
use crate::kernel::tangent_pairs::Names;

/// The window of the second view while it is shown, and the loci that are
/// not in the first view only.
#[derive(Clone, Debug, Default)]
pub(crate) struct SecondView {
    window: Option<[f64; 6]>,
    loci: BTreeMap<usize, [bool; 2]>,
    dot_plots: BTreeMap<Id, bool>,
    primary_update: bool,
}

impl Construction {
    /// The application window size. A standalone construction has no window.
    pub fn window_size(&self) -> [u32; 2] {
        self.window_size
    }

    /// Publishes an application resize and recomputes its view readers.
    pub fn set_window_size(&mut self, size: [u32; 2]) -> bool {
        if self.window_size == size {
            return false;
        }
        self.window_size = size;
        self.update_view_readers()
    }

    /// The window of the second graphics view, when it is shown.
    pub fn second_view(&self) -> Option<[f64; 6]> {
        self.second_view.window
    }

    /// Publishes which stacked plots the second view draws, paired with
    /// whether the first view also draws each plot.
    pub fn set_second_view_and_dot_plots(
        &mut self,
        window: Option<[f64; 6]>,
        dot_plots: BTreeMap<Id, bool>,
    ) -> bool {
        let changed = self.second_view.dot_plots != dot_plots;
        if changed {
            self.second_view.dot_plots = dot_plots;
        }
        if self.second_view.window == window {
            changed && self.update_view_readers()
        } else {
            self.set_second_view(window)
        }
    }

    pub(crate) fn update_primary_view_readers(&mut self) -> bool {
        self.second_view.primary_update = true;
        let changed = self.update_view_readers();
        self.second_view.primary_update = false;
        changed
    }

    /// The view whose drawable supplies a density plot's list coordinates.
    pub(crate) fn dot_plot_view(&self, owner: Option<Id>) -> [f64; 6] {
        let use_second = owner
            .and_then(|id| self.second_view.dot_plots.get(&id))
            .is_some_and(|&in_first| !in_first || !self.second_view.primary_update);
        self.second_view
            .window
            .filter(|_| use_second)
            .unwrap_or_else(|| self.view())
    }

    pub(super) fn discard_dot_plot_views_since(&mut self, len: usize) {
        self.second_view.dot_plots.split_off(&Id(len));
    }

    /// Sets the window of the second graphics view, `None` when it is not
    /// shown, and recomputes the objects that read it. Returns whether any
    /// needed an update.
    pub fn set_second_view(&mut self, window: Option<[f64; 6]>) -> bool {
        let valid = |[xmin, xmax, ymin, ymax, xscale, yscale]: &[f64; 6]| {
            [xmin, xmax, ymin, ymax, xscale, yscale]
                .iter()
                .all(|v| v.is_finite())
                && xmax > xmin
                && ymax > ymin
                && *xscale > 0.0
                && *yscale > 0.0
        };
        if window.as_ref().is_some_and(|window| !valid(window)) || self.second_view.window == window
        {
            return false;
        }
        self.second_view.window = window;
        self.update_sampled();
        self.redraw_density_plots(window.is_some()) | self.update_view_readers()
    }

    /// Sets whether the locus `id` is shown in each of the two views.
    pub fn set_locus_shown(&mut self, id: Id, shown: [bool; 2]) {
        let before = self.second_view.loci.get(&id.0).copied();
        if before.unwrap_or([true, false]) == shown {
            return;
        }
        if shown == [true, false] {
            self.second_view.loci.remove(&id.0);
        } else {
            self.second_view.loci.insert(id.0, shown);
        }
        self.update_sampled();
    }

    /// The loci are sampled in the windows of `old`.
    pub(crate) fn carry_sampling_views_from(&mut self, old: &Construction, names: &Names) {
        for &(owner, _) in &self.loci {
            let was = self.counterpart(owner, old, names);
            if let Some(&shown) = was.and_then(|was| old.second_view.loci.get(&was.0)) {
                self.second_view.loci.insert(owner, shown);
            }
        }
        self.set_second_view(old.second_view());
        if let Some([xmin, xmax, ymin, ymax, xscale, yscale]) = old.locus_view {
            self.set_locus_view(xmin, xmax, ymin, ymax, xscale, yscale);
        }
    }

    /// Where the locus is shown, and the window of the second view; `None`
    /// for a document with one view.
    pub(crate) fn locus_views(&self, id: Id) -> Option<([bool; 2], Option<[f64; 6]>)> {
        let shown = self.second_view.loci.get(&id.0).copied();
        (shown.is_some() || self.second_view.window.is_some())
            .then(|| (shown.unwrap_or([true, false]), self.second_view.window))
    }

    /// The sampling window of the first view alone.
    pub fn first_locus_view(&self) -> Option<[f64; 6]> {
        self.locus_view
    }

    /// Bounds and scales shared by geometry that reads all shown views.
    pub(crate) fn live_geometry_view(&self) -> Option<[f64; 6]> {
        self.with_second_view(self.view_state.or(self.locus_view))
    }

    /// `first` with the window of the second view (`Kernel.getXmin` and
    /// the others: the smallest bound, the largest bound and scale).
    pub(crate) fn with_second_view(&self, first: Option<[f64; 6]>) -> Option<[f64; 6]> {
        let Some(b) = self.second_view.window else {
            return first;
        };
        let a = first.unwrap_or(super::locus::HEADLESS_VIEW);
        Some([
            a[0].min(b[0]),
            a[1].max(b[1]),
            a[2].min(b[2]),
            a[3].max(b[3]),
            a[4].max(b[4]),
            a[5].max(b[5]),
        ])
    }
}

/// Whether the object follows every change of a graphics window.
pub(crate) fn reads_view(c: &Construction, def: &Def) -> bool {
    matches!(
        def,
        Def::Point(
            PointDef::ViewCorner { .. }
                | PointDef::DrawableCorner { .. }
                | PointDef::ImageVertex { .. }
        ) | Def::Measure(MeasureDef::AxisStep { .. } | MeasureDef::Attach(_))
            | Def::Vector(VectorDef::ApplyMatrix {
                kind: crate::Kind::Function,
                ..
            })
    ) || matches!(def, Def::Chart(chart) if chart.reads_view(c))
}

/// The corner of a view in an expression, as in `x(Corner(1))`.
pub(crate) fn nested_corner(c: &Construction, text: &str) -> Option<Result<Def, String>> {
    let ("Corner", args) = crate::script::split_call(text)? else {
        return None;
    };
    parse_view_corner(c, &args).map(|corner| corner.map(Def::Point))
}

#[cfg(test)]
mod tests {
    use crate::kernel::Value;
    use crate::script::exec;

    #[test]
    fn corners_of_the_second_view_need_one() {
        let mut c = crate::Construction::default();
        exec(&mut c, "A = Corner(2, 1)").unwrap();
        exec(&mut c, "B = Corner(1)").unwrap();
        let (a, b) = (c.id("A").unwrap(), c.id("B").unwrap());
        assert!(!c.value(a).is_defined());
        let first = c.value(b);
        assert!(c.set_second_view(Some([0.0, 10.0, -5.0, 5.0, 20.0, 20.0])));
        assert_eq!(c.value(a), Value::Point { x: -0.05, y: -5.05 });
        assert_eq!(c.value(b), first);
        assert!(c.set_second_view(None));
        assert!(!c.value(a).is_defined());
    }

    #[test]
    fn expressions_follow_the_windows_they_read() {
        let mut c = crate::Construction::default();
        for line in [
            "a = x(Corner(1)) + 1",
            "b = x(Corner(2, 3))",
            "P = Corner(3) + (1, 1)",
            "L = {x(Corner(1)), 2}",
            "f(x) = x(Corner(1)) x",
            "g = f(2)",
            "d = 2 AxisStepX()",
            "n = 2",
            "e = y(Corner(n, 1))",
            "Q = (x(Corner(1)), 2)",
            "S = \"w = \" + (x(Corner(1)))",
        ] {
            exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        let number = |c: &crate::Construction, label: &str| match c.value(c.id(label).unwrap()) {
            Value::Number(n) => n,
            Value::Point { x, y } => x + y,
            other => panic!("{label} is {other:?}"),
        };
        assert!(c.set_view(0.0, 10.0, -5.0, 5.0, 20.0, 20.0));
        assert!(c.set_second_view(Some([-4.0, 4.0, -1.0, 1.0, 10.0, 10.0])));
        for (label, value) in [
            ("a", 0.95),
            ("b", 4.1),
            ("P", 10.05 + 5.05 + 2.0),
            ("g", -0.1),
            ("e", -1.1),
            ("Q", 1.95),
        ] {
            assert!(
                (number(&c, label) - value).abs() < 1e-9,
                "{label}: {}",
                number(&c, label)
            );
        }
        let step = number(&c, "d");
        assert!(c.set_view(0.0, 1000.0, -500.0, 500.0, 0.2, 0.2));
        assert!(number(&c, "d") > step);
        assert!((number(&c, "a") + 4.0).abs() < 1e-9);
        let first = c.id("L").unwrap();
        exec(&mut c, "l = Element(L, 1)").unwrap();
        assert!((number(&c, "l") + 5.0).abs() < 1e-9, "{:?}", c.value(first));
    }

    #[test]
    fn the_shared_window_spans_both_views() {
        let mut c = crate::Construction::default();
        c.set_locus_view(-1.0, 1.0, -2.0, 2.0, 50.0, 50.0);
        c.set_second_view(Some([0.0, 10.0, -1.0, 5.0, 20.0, 80.0]));
        assert_eq!(c.locus_view(), Some([-1.0, 10.0, -2.0, 5.0, 50.0, 80.0]));
        c.set_second_view(Some([0.0, f64::NAN, -1.0, 5.0, 20.0, 80.0]));
        assert_eq!(c.locus_view().unwrap()[1], 10.0);
    }

    #[test]
    fn a_matrix_image_of_a_function_follows_the_live_views_without_a_locus() {
        let mut c =
            crate::script::load("f(x) = x\ng = ApplyMatrix({{2, 0}, {0, 3}}, f)\nP = Point(g, 1)")
                .unwrap();
        let g = c.id("g").unwrap();
        let p = c.id("P").unwrap();
        assert!(!c.has_loci());

        assert!(c.set_view(0.0, 10.0, -2.0, 2.0, 50.0, 50.0));
        assert_eq!(
            c.value(g),
            Value::Curve {
                start: -14.0,
                end: 24.0
            }
        );
        assert_eq!(c.value(p), Value::Point { x: 48.0, y: 72.0 });

        c.set_locus_view(-10.0, 10.0, -5.0, 5.0, 50.0, 50.0);
        assert_eq!(
            c.value(g),
            Value::Curve {
                start: -14.0,
                end: 24.0
            }
        );

        assert!(c.set_second_view(Some([-5.0, 6.0, -3.0, 3.0, 20.0, 20.0])));
        assert_eq!(
            c.value(g),
            Value::Curve {
                start: -26.0,
                end: 31.0
            }
        );
        assert_eq!(c.value(p), Value::Point { x: 62.0, y: 93.0 });

        assert!(c.set_second_view(None));
        assert_eq!(
            c.value(g),
            Value::Curve {
                start: -14.0,
                end: 24.0
            }
        );
    }
}
