//! Which objects leave a trace in the graphics view.

use super::Workbench;
use geo_kernel::{Id, Kind};

impl Workbench {
    /// Whether the object leaves a trace: the flag set here, else the one of
    /// its file.
    pub fn is_traced(&self, id: Id) -> bool {
        let c = &self.construction;
        let flag = c.appearance(id).trace.or_else(|| {
            self.file_object_styles
                .get(c.label(id))
                .and_then(|style| style.trace)
        });
        flag == Some(true) && traceable(c.kind(id))
    }

    /// Whether any object may leave a trace.
    pub fn has_traces(&self) -> bool {
        self.construction
            .appearances()
            .any(|(_, style)| style.trace == Some(true))
            || self
                .file_object_styles
                .values()
                .any(|style| style.trace == Some(true))
    }
}

/// Kinds with a `drawTrace`.
fn traceable(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Point
            | Kind::Line
            | Kind::Segment
            | Kind::Ray
            | Kind::Vector
            | Kind::Circle
            | Kind::Conic
            | Kind::Arc
            | Kind::Sector
            | Kind::Function
            | Kind::Curve
            | Kind::ImplicitCurve
            | Kind::Locus
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::List
    )
}
