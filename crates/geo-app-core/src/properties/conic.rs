// Equation choices follow GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/ConicEqnModel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Equation choices for the selected conics and conic parts.

use geo_kernel::{ConicType, Construction, Def, Id};

/// Stable inspector values, also used to look up the choice labels.
pub const CONIC_EQUATIONS: [&str; 7] = [
    "Ogólna",
    "Kanoniczna",
    "Parametryczna",
    "Jawna",
    "Postać wprowadzona",
    "Postać wierzchołkowa",
    "Postać stożkowa",
];

pub struct ConicForms([bool; CONIC_EQUATIONS.len()]);

impl ConicForms {
    pub fn for_selection(c: &Construction, ids: impl IntoIterator<Item = Id>) -> Self {
        use ConicType::*;
        let mut common = Self([true; CONIC_EQUATIONS.len()]);
        let mut first_type = None;
        for id in ids {
            let data = c.conic(id).or_else(|| c.arc(id).map(|part| part.conic));
            let ty = data.map(|d| d.ty);
            let zero = |value: f64| value.abs() < geo_kernel::tol::STANDARD_PRECISION;
            let specific = data.is_some_and(|d| match d.ty {
                Circle | DoubleLine | IntersectingLines | ParallelLines => true,
                Ellipse | Hyperbola => zero(d.matrix[3]),
                Parabola => zero(d.matrix[0]) || zero(d.matrix[1]),
                _ => false,
            }) && first_type.is_none_or(|first| first == ty);
            first_type.get_or_insert(ty);
            let explicit =
                data.is_some_and(|d| !zero(d.matrix[5]) && zero(d.matrix[3]) && zero(d.matrix[1]));
            let vertex = explicit && data.is_some_and(|d| !zero(d.matrix[0]));
            let conic = vertex
                || data.is_some_and(|d| {
                    !zero(d.matrix[1])
                        && !zero(d.matrix[4])
                        && zero(d.matrix[0])
                        && zero(d.matrix[3])
                });
            let input = matches!(c.def(id), Def::Equation(_));
            for (common, allowed) in common
                .0
                .iter_mut()
                .zip([true, specific, true, explicit, input, vertex, conic])
            {
                *common &= allowed;
            }
        }
        common
    }

    pub fn allows(&self, choice: usize) -> bool {
        self.0.get(choice).copied().unwrap_or(false)
    }

    pub fn choices(&self) -> impl Iterator<Item = (usize, &'static str)> + '_ {
        [1, 3, 4, 0, 5, 6, 2]
            .into_iter()
            .filter(|&choice| self.allows(choice))
            .map(|choice| (choice, CONIC_EQUATIONS[choice]))
    }
}
