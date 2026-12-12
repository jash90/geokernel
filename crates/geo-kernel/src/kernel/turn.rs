// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoImage.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Turning an independent object about a point by its own definition
//! (`Rotatable.rotate(phi, Q)`), as the Move Rotate tool does
//! (`EuclidianController.rotateElement`).

use super::image::{ImageCorner, ImagePlacement};
use super::{Construction, Def, EquationForm, Error, Id, Value};
use crate::algo;
use crate::algo::vector::VectorDef;

impl Construction {
    /// Whether `id` is independent and `Rotatable` with its own
    /// definition: a free vector, a line or conic given by an equation
    /// that reads no object, or an image placed in the world by
    /// coordinates (`GeoImage.isRotateMoveable`: no absolute screen
    /// location, and every corner an unlabelled free point). A free point
    /// turns too, but by its coordinates.
    pub fn turns_by_definition(&self, id: Id) -> bool {
        match self.defs.get(id.0) {
            Some(Def::Vector(VectorDef::Free { .. })) => true,
            Some(&Def::Equation(d)) => crate::expr::equation::parents(self, d).is_empty(),
            Some(Def::Image(_)) => self.image_turns(id),
            _ => false,
        }
    }

    /// `GeoImage.hasChangeableLocation` without an absolute screen
    /// location: every corner is given by coordinates or not at all.
    fn image_turns(&self, id: Id) -> bool {
        self.image(id).is_some_and(|image| match image.placement {
            ImagePlacement::World {
                corners,
                screen_coords: false,
                ..
            } => corners
                .iter()
                .flatten()
                .all(|corner| matches!(corner, ImageCorner::Coordinates(_))),
            _ => false,
        })
    }

    /// Places the image `id` (see [`Self::turns_by_definition`]) by its
    /// first, second and fourth corners in the world, as `GeoImage.rotate`
    /// leaves it, and recomputes what depends on it.
    pub fn set_image_corners(&mut self, id: Id, corners: [[f64; 2]; 3]) -> Result<usize, Error> {
        if !self.image_turns(id) {
            return Err(Error::NotFree(self.label(id).to_owned()));
        }
        if corners.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::NotFinite);
        }
        let image = self
            .images
            .instances
            .get_mut(&id)
            .ok_or(Error::UnknownObject)?;
        image.placement = ImagePlacement::World {
            corners: corners.map(|xy| Some(ImageCorner::Coordinates(xy))),
            centered: false,
            screen_coords: false,
        };
        Ok(self.propagate(id))
    }

    /// The first, second and fourth corners of the image `id` in the
    /// world (`GeoImage.calculateCornerPoint` of 1, 2 and 4).
    pub fn image_corners(&self, id: Id) -> Option<[[f64; 2]; 3]> {
        let corner = |index| match self.image_vertex(id, index)? {
            Value::Point { x, y } => Some([x, y]),
            _ => None,
        };
        Some([corner(1)?, corner(2)?, corner(4)?])
    }

    /// The coefficients of a line or conic given by an equation, in the
    /// order [`Self::set_equation_coefficients`] takes them: `a`, `b`, `c`
    /// of `a x + b y + c = 0`, or `A`, `B`, `C`, `D`, `E`, `F` of
    /// `A x² + B x y + C y² + D x + E y + F = 0`.
    pub fn equation_coefficient_values(&self, id: Id) -> Option<Vec<f64>> {
        let &Def::Equation(d) = self.defs.get(id.0)? else {
            return None;
        };
        if d.is_conic() {
            let m = self.conic(id)?.matrix;
            Some(vec![m[0], 2.0 * m[3], m[1], 2.0 * m[4], 2.0 * m[5], m[2]])
        } else {
            match self.values[id.0] {
                Value::Line { a, b, c } => Some(vec![a, b, c]),
                _ => None,
            }
        }
    }

    /// Gives a line or conic defined by an equation that reads no object
    /// the constant coefficients `values` (see
    /// [`Self::equation_coefficient_values`]) and recomputes what depends on it.
    pub fn set_equation_coefficients(&mut self, id: Id, values: &[f64]) -> Result<usize, Error> {
        let &Def::Equation(d) = self.defs.get(id.0).ok_or(Error::UnknownObject)? else {
            return Err(Error::NotFree(self.label(id).to_owned()));
        };
        if values.iter().any(|v| !v.is_finite()) {
            return Err(Error::NotFinite);
        }
        if !crate::expr::equation::set_constant_coefficients(self, d, values) {
            return Err(Error::NotFree(self.label(id).to_owned()));
        }
        // `translateMatrix` clears the definition of a conic: it prints
        // its implicit equation.
        if d.is_conic() && matches!(self.equation_forms.get(&id), Some((EquationForm::User, _))) {
            self.set_equation_form(id, EquationForm::Implicit)?;
        }
        // A saved file keeps the turned equation, not the typed one.
        self.remember_construction_source(id, &equation_text(values));
        let (value, record) = crate::expr::equation::initialize(self, d);
        self.finish_turn(id, value, record)
    }

    /// Turns the independent object `id` by `angle` about `center`
    /// (`rotate(phi, Q)` of `GeoVector`, `GeoLine` and `GeoConicND`): a
    /// vector turns about itself, a line and a conic about the centre. A
    /// conic loses its typed definition; a line keeps it.
    pub fn turn(&mut self, id: Id, angle: f64, center: (f64, f64)) -> Result<usize, Error> {
        self.reset_replay_flags();
        let def = *self.defs.get(id.0).ok_or(Error::UnknownObject)?;
        let (cos, sin) = (angle.cos(), angle.sin());
        match def {
            Def::Vector(VectorDef::Free { x, y }) => {
                // `GeoVec3D.rotateXY`
                self.move_point(id, x * cos - y * sin, x * sin + y * cos)
            }
            Def::Image(_) if self.image_turns(id) => {
                // `GeoImage.rotate(phi, Q)`: each corner by
                // `GeoPoint.rotate(phi, Q)`
                let corners = self
                    .image_corners(id)
                    .ok_or_else(|| Error::NotFree(self.label(id).to_owned()))?;
                let (qx, qy) = center;
                let turned = corners.map(|[x, y]| {
                    [
                        (x - qx) * cos + (qy - y) * sin + qx,
                        (x - qx) * sin + (y - qy) * cos + qy,
                    ]
                });
                self.set_image_corners(id, turned)
            }
            Def::Equation(d) if self.turns_by_definition(id) => {
                let values = if d.is_conic() {
                    let mut record = self
                        .conic(id)
                        .ok_or_else(|| Error::NotFree(self.label(id).to_owned()))?;
                    record.rotate(angle, Some(center));
                    let m = record.matrix;
                    vec![m[0], 2.0 * m[3], m[1], 2.0 * m[4], 2.0 * m[5], m[2]]
                } else {
                    let Value::Line { a: x, b: y, c: z } = self.values[id.0] else {
                        return Err(Error::NotFree(self.label(id).to_owned()));
                    };
                    // `GeoLine.rotate(phi, Q)`
                    let (qx, qy) = center;
                    let x0 = x * cos - y * sin;
                    let y0 = x * sin + y * cos;
                    let z = z + (x * qx + y * qy) * (1.0 - cos) + (y * qx - x * qy) * sin;
                    vec![x0, y0, z]
                };
                // The same path as a replay of the journal, so that the
                // values come out the same bit for bit.
                self.set_equation_coefficients(id, &values)
            }
            _ => Err(Error::NotFree(self.label(id).to_owned())),
        }
    }

    fn finish_turn(
        &mut self,
        id: Id,
        value: Value,
        record: Option<algo::conic_nd::ConicData>,
    ) -> Result<usize, Error> {
        if let Some(record) = record {
            if let Some(slot) = self.conic_slot(id.0) {
                self.conics[slot].1 = record;
            }
        }
        if let Some((_, revision)) = self.equation_forms.get_mut(&id) {
            *revision = revision.wrapping_add(1);
        }
        self.values[id.0] = value;
        Ok(self.propagate(id))
    }
}

/// The equation of the coefficients `values` (see
/// [`Construction::equation_coefficient_values`]), each printed so that it
/// reads back exactly.
fn equation_text(values: &[f64]) -> String {
    const LINE: [&str; 3] = ["x", "y", ""];
    const CONIC: [&str; 6] = ["x^2", "x y", "y^2", "x", "y", ""];
    let terms: &[&str] = if values.len() == 3 { &LINE } else { &CONIC };
    let mut text = String::new();
    for (&v, term) in values.iter().zip(terms) {
        if !text.is_empty() {
            text.push_str(" + ");
        }
        let number = if v < 0.0 {
            format!("({v})")
        } else {
            format!("{v}")
        };
        text.push_str(&number);
        if !term.is_empty() {
            text.push(' ');
            text.push_str(term);
        }
    }
    text.push_str(" = 0");
    text
}

#[cfg(test)]
mod tests {
    use crate::script::load;
    use crate::Value;

    #[test]
    fn a_line_turns_about_the_centre_and_keeps_its_typed_equation() {
        let mut c = load("f: y = 1").unwrap();
        let f = c.id("f").unwrap();
        assert!(c.turns_by_definition(f));
        c.turn(f, std::f64::consts::FRAC_PI_2, (0.0, 0.0)).unwrap();
        let Value::Line { a, b, c: d } = c.value(f) else {
            panic!("{:?}", c.value(f));
        };
        // x = -1
        assert!((a - -1.0).abs() < 1e-12 && b.abs() < 1e-12 && (d - -1.0).abs() < 1e-12);
        assert_eq!(c.equation_coefficient_values(f).unwrap().len(), 3);
        let source = c.construction_source(f).unwrap().to_owned();
        let copy = load(&format!("f: {source}")).unwrap();
        assert_eq!(copy.value(copy.id("f").unwrap()), c.value(f));
    }

    #[test]
    fn a_conic_turns_and_a_dependent_line_is_not_independent() {
        let mut c = load("a = 2\nc: x^2 / 4 + y^2 = 1\ng: y = a x").unwrap();
        let conic = c.id("c").unwrap();
        assert!(!c.turns_by_definition(c.id("g").unwrap()));
        c.turn(conic, std::f64::consts::FRAC_PI_2, (0.0, 0.0))
            .unwrap();
        let m = c.conic(conic).unwrap().matrix;
        assert!(
            (m[0] - 1.0).abs() < 1e-12 && (m[1] - 0.25).abs() < 1e-12,
            "{m:?}"
        );
        let again = c.equation_coefficient_values(conic).unwrap();
        let mut copy = load("c: x^2 / 4 + y^2 = 1").unwrap();
        let id = copy.id("c").unwrap();
        copy.set_equation_coefficients(id, &again).unwrap();
        assert_eq!(copy.conic(id).unwrap().matrix, m);
    }

    #[test]
    fn a_free_vector_turns_about_itself() {
        let mut c = load("u = (2, 1)").unwrap();
        let u = c.id("u").unwrap();
        c.turn(u, std::f64::consts::PI, (5.0, 5.0)).unwrap();
        let Value::Vector { x, y } = c.value(u) else {
            panic!();
        };
        assert!((x + 2.0).abs() < 1e-12 && (y + 1.0).abs() < 1e-12);
    }
}
