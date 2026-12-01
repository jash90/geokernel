// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/GeoImplicitCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Polynomial.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The image of an implicit curve under `Translate`, `Mirror` (`Reflect`)
//! in a point or a line, `Rotate` and `Dilate`. `GeoImplicitCurve`
//! substitutes the inverse map into its polynomial and reads the
//! coefficients of the expanded result (`translate`, `mirror`, `rotate`,
//! `dilate`, `updateCoeffFromExpr`); the matrix spans the highest powers of
//! x and of y that remain (`Polynomial.getCoeff`). The inversion in a
//! circle is not made: the reference expands a rational substitution in an
//! order of its own.

use super::{add, Coefficients, Record, Source};
use crate::algo::transform::{parse_transform_for, TransformDef};
use crate::algo::Group;
use crate::kernel::EquationForm;
use crate::{Construction, Id, Kind, Value};

/// The map of an implicit curve's image.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ImplicitMap {
    Translate {
        by: Id,
    },
    /// A mirror in a point or a line, a rotation or a dilation.
    Map(TransformDef),
}

impl ImplicitMap {
    pub(super) fn parents(self, parents: &mut Vec<Id>) {
        match self {
            Self::Translate { by } => parents.push(by),
            Self::Map(def) => parents.extend_from_slice(def.parents().as_slice()),
        }
    }
}

/// Defines `name = rhs` when `rhs` maps an implicit curve; `None` leaves
/// the line to the other readers.
pub(crate) fn exec(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (command, args) = crate::script::split_call(rhs)?;
    if !matches!(
        command,
        "Translate" | "Mirror" | "Reflect" | "Rotate" | "Dilate"
    ) {
        return None;
    }
    let args: Vec<&str> = args.iter().map(|arg| arg.trim()).collect();
    let source = c.id(args.first()?)?;
    if c.kind(source) != Kind::ImplicitCurve {
        return None;
    }
    let map = if command == "Translate" {
        let &[_, by] = args.as_slice() else {
            return Some(Err(format!(
                "`Translate` does not take {} argument(s)",
                args.len()
            )));
        };
        match c.id(by).filter(|&v| c.kind(v) == Kind::Vector) {
            Some(by) => ImplicitMap::Translate { by },
            None => return Some(Err(format!("`{by}` is not a vector"))),
        }
    } else {
        match parse_transform_for(c, command, &args, &[Kind::ImplicitCurve]) {
            Ok(
                def @ (TransformDef::MirrorPoint { .. }
                | TransformDef::MirrorLine { .. }
                | TransformDef::Rotate { .. }
                | TransformDef::Dilate { .. }),
            ) => ImplicitMap::Map(def),
            Ok(_) => return None,
            Err(error) => return Some(Err(error)),
        }
    };
    let start = c.checkpoint();
    let made = add(c, name, Record::new(Source::Transform { source, map })).and_then(|id| {
        c.set_equation_form(id, EquationForm::User)?;
        Ok(id)
    });
    Some(match made {
        Ok(id) => {
            c.remember_construction_source(id, rhs);
            Ok(Some(id))
        }
        Err(error) => {
            c.discard_since(start);
            Err(error.to_string())
        }
    })
}

/// The coefficients of the image of `source` under `map`.
pub(super) fn coefficients(c: &Construction, source: Id, map: ImplicitMap) -> Option<Coefficients> {
    let p = c.implicit_coefficients(source)?;
    let [x, y] = inverse(c, map)?;
    Some(compose(p, x, y))
}

/// The point of the source an image point comes from, as affine forms
/// `[a, b, e]` of the image coordinates: `x = a X + b Y + e`.
fn inverse(c: &Construction, map: ImplicitMap) -> Option<[[f64; 3]; 2]> {
    match map {
        ImplicitMap::Translate { by } => match c.value(by) {
            Value::Vector { x, y } => Some([[1.0, 0.0, -x], [0.0, 1.0, -y]]),
            _ => None,
        },
        ImplicitMap::Map(def) => {
            let map = def.map(c)?;
            let (e, f) = map.point(0.0, 0.0);
            let (ax, cy) = map.point(1.0, 0.0);
            let (bx, dy) = map.point(0.0, 1.0);
            let (a, b, cc, d) = (ax - e, bx - e, cy - f, dy - f);
            let det = a * d - b * cc;
            if det == 0.0 || !det.is_finite() {
                return None;
            }
            Some([
                [d / det, -b / det, (b * f - d * e) / det],
                [-cc / det, a / det, (cc * e - a * f) / det],
            ])
        }
    }
}

/// `p(x(X, Y), y(X, Y))` for the affine forms `x` and `y`, trimmed to the
/// highest powers of X and of Y with a coefficient.
fn compose(p: &[Vec<f64>], x: [f64; 3], y: [f64; 3]) -> Coefficients {
    let degree = p
        .iter()
        .enumerate()
        .flat_map(|(i, row)| {
            row.iter()
                .enumerate()
                .filter(|&(_, &v)| v != 0.0)
                .map(move |(j, _)| i + j)
        })
        .max()
        .unwrap_or(0);
    let n = degree + 1;
    let zero = || vec![vec![0.0; n]; n];
    let powers = |[a, b, e]: [f64; 3]| {
        let mut linear = zero();
        linear[0][0] = e;
        if n > 1 {
            linear[1][0] = a;
            linear[0][1] = b;
        }
        let mut out = vec![zero()];
        out[0][0][0] = 1.0;
        for k in 1..n {
            let next = multiply(&out[k - 1], &linear, n);
            out.push(next);
        }
        out
    };
    let (xs, ys) = (powers(x), powers(y));
    let mut q = zero();
    for (i, row) in p.iter().enumerate() {
        let mut inner = zero();
        let mut any = false;
        for (j, &v) in row.iter().enumerate() {
            if v == 0.0 {
                continue;
            }
            any = true;
            for (k, power_row) in ys[j].iter().enumerate() {
                for (l, &w) in power_row.iter().enumerate() {
                    inner[k][l] += v * w;
                }
            }
        }
        if !any {
            continue;
        }
        for (k, term_row) in multiply(&xs[i], &inner, n).iter().enumerate() {
            for (l, &w) in term_row.iter().enumerate() {
                q[k][l] += w;
            }
        }
    }
    let rows = q
        .iter()
        .rposition(|row| row.iter().any(|&v| v != 0.0))
        .map_or(1, |i| i + 1);
    let columns = q
        .iter()
        .filter_map(|row| row.iter().rposition(|&v| v != 0.0))
        .max()
        .map_or(1, |j| j + 1);
    q.truncate(rows);
    for row in &mut q {
        row.truncate(columns);
    }
    q
}

/// The product of two polynomials of total degree below `n`, dropping the
/// terms of degree `n` or more in either variable.
fn multiply(a: &[Vec<f64>], b: &[Vec<f64>], n: usize) -> Coefficients {
    let mut out = vec![vec![0.0; n]; n];
    for (i1, row1) in a.iter().enumerate() {
        for (j1, &u) in row1.iter().enumerate() {
            if u == 0.0 {
                continue;
            }
            for (i2, row2) in b.iter().enumerate().take(n - i1) {
                for (j2, &v) in row2.iter().enumerate().take(n - j1) {
                    out[i1 + i2][j1 + j2] += u * v;
                }
            }
        }
    }
    out
}

/// Whether `id` is such an image, which prints no equation in its input
/// form (the reference's image has no definition to print).
pub(crate) fn is_image(c: &Construction, id: Id) -> bool {
    matches!(
        c.def(id),
        crate::Def::ImplicitCurve(index)
            if matches!(c.implicit_curves[index as usize].1.source, Source::Transform { .. })
    )
}

#[cfg(test)]
mod tests {
    use crate::script::{exec, load};

    fn coefficients(line: &str) -> Vec<Vec<f64>> {
        let mut c =
            load("A = (1, 2)\nB = (3, 1)\nu = Vector((1, 1))\nl = Line(A, B)\nm: x^3 + y^3 = 2\n")
                .unwrap();
        exec(&mut c, line).unwrap();
        c.implicit_coefficients(c.id("a").unwrap())
            .unwrap()
            .to_vec()
    }

    fn close(a: &[Vec<f64>], b: &[Vec<f64>]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(r, s)| {
                r.len() == s.len() && r.iter().zip(s).all(|(x, y)| (x - y).abs() < 1e-9)
            })
    }

    /// The matrices the reference records for `x^3 + y^3 = 2`.
    #[test]
    fn the_image_is_the_curve_with_the_inverse_map_substituted() {
        let translated = [
            vec![-4.0, 3.0, -3.0, 1.0],
            vec![3.0, 0.0, 0.0, 0.0],
            vec![-3.0, 0.0, 0.0, 0.0],
            vec![1.0, 0.0, 0.0, 0.0],
        ];
        assert!(close(&coefficients("a = Translate(m, u)"), &translated));
        let mirrored = [
            vec![70.0, -48.0, 12.0, -1.0],
            vec![-12.0, 0.0, 0.0, 0.0],
            vec![6.0, 0.0, 0.0, 0.0],
            vec![-1.0, 0.0, 0.0, 0.0],
        ];
        assert!(close(&coefficients("a = Reflect(m, A)"), &mirrored));
        let dilated = [
            vec![-0.875, 1.5, 0.75, 0.125],
            vec![0.375, 0.0, 0.0, 0.0],
            vec![0.375, 0.0, 0.0, 0.0],
            vec![0.125, 0.0, 0.0, 0.0],
        ];
        assert!(close(&coefficients("a = Dilate(m, 2, A)"), &dilated));
        let in_line = coefficients("a = Reflect(m, l)");
        assert!((in_line[0][0] - 70.0).abs() < 1e-9 && (in_line[3][0] + 0.296).abs() < 1e-9);
        let rotated = coefficients("a = Rotate(m, 90°, A)");
        assert!((rotated[0][0] - 24.0).abs() < 1e-9 && (rotated[1][0] + 27.0).abs() < 1e-9);
    }

    #[test]
    fn the_image_follows_its_inputs_and_prints_no_equation() {
        let mut c = load("u = Vector((1, 1))\nm: x^3 + y^3 = 2\na = Translate(m, u)\n").unwrap();
        let a = c.id("a").unwrap();
        assert_eq!(c.formatted_equation(a).as_deref(), Some(""));
        assert_eq!(c.construction_source(a), Some("Translate(m, u)"));
        exec(&mut c, "u = Vector((2, 0))").unwrap();
        let coefficients = c.implicit_coefficients(a).unwrap();
        // (x - 2)^3 + y^3 - 2
        assert!((coefficients[0][0] + 10.0).abs() < 1e-9);
        assert!(exec(&mut c, "b = Reflect(m, Circle((0, 0), 1))").is_err());
    }
}
