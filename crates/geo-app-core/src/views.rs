//! The two graphics views, by number.

/// A graphics view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ViewId {
    #[default]
    First,
    Second,
}

impl ViewId {
    pub const ALL: [ViewId; 2] = [ViewId::First, ViewId::Second];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn other(self) -> Self {
        match self {
            ViewId::First => ViewId::Second,
            ViewId::Second => ViewId::First,
        }
    }

    /// The id of its panel (`App.VIEW_EUCLIDIAN`, `App.VIEW_EUCLIDIAN2`).
    pub fn panel(self) -> i32 {
        match self {
            ViewId::First => 1,
            ViewId::Second => 16,
        }
    }

    /// The view of a panel.
    pub fn of_panel(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|view| view.panel() == id)
    }

    pub(crate) fn bit(self) -> u8 {
        1 << self.index()
    }
}

/// The borders and the scales of a view.
pub fn view_window(view: &crate::interact::ViewTransform) -> [f64; 6] {
    let v = view.view();
    [v.xmin, v.xmax, v.ymin, v.ymax, view.xscale(), view.yscale()]
}
