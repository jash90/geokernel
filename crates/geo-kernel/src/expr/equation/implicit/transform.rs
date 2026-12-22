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
//! circle (`mirror(GeoConicND)`) expands the rational substitution in the
//! reference's own order (`plugInRatPoly`) and prints the equation of its
//! coefficients.

use super::{add, Coefficients, Record, Source, MAX_DEGREE};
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
    /// The inversion in a circle.
    Invert {
        circle: Id,
    },
}

impl ImplicitMap {
    pub(super) fn parents(self, parents: &mut Vec<Id>) {
        match self {
            Self::Translate { by } => parents.push(by),
            Self::Map(def) => parents.extend_from_slice(def.parents().as_slice()),
            Self::Invert { circle } => parents.push(circle),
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
    let circle = match args.as_slice() {
        &[_, mirror] if matches!(command, "Mirror" | "Reflect") => {
            c.id(mirror).filter(|&k| c.kind(k) == Kind::Circle)
        }
        _ => None,
    };
    let map = if let Some(circle) = circle {
        ImplicitMap::Invert { circle }
    } else if command == "Translate" {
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
    if let ImplicitMap::Invert { circle } = map {
        let Value::Circle { cx, cy, r } = c.value(circle) else {
            return None;
        };
        return invert(p, cx, cy, r);
    }
    let [x, y] = inverse(c, map)?;
    Some(compose(p, x, y))
}

/// `Kernel.STANDARD_PRECISION`.
const STANDARD_PRECISION: f64 = 1e-8;

/// `getDeg`: the highest total degree with a coefficient above the
/// standard precision.
fn total_degree(p: &[Vec<f64>]) -> usize {
    p.iter()
        .enumerate()
        .flat_map(|(x, row)| {
            row.iter()
                .enumerate()
                .filter(|&(_, &v)| v.abs() > STANDARD_PRECISION)
                .map(move |(y, _)| x + y)
        })
        .max()
        .unwrap_or(0)
}

/// `polyMult`: `dest = dest * src` for the given degrees.
fn poly_mult(dest: &mut [Vec<f64>], src: &[[f64; 3]; 3], dest_deg: (usize, usize)) {
    let (dx, dy) = dest_deg;
    let mut result = vec![vec![0.0; dy + 3]; dx + 3];
    for (n, row) in result.iter_mut().enumerate() {
        for (m, out) in row.iter_mut().enumerate() {
            let mut sum = 0.0;
            for k in n.saturating_sub(2)..=n.min(dx) {
                for j in m.saturating_sub(2)..=m.min(dy) {
                    sum += dest[k][j] * src[n - k][m - j];
                }
            }
            *out = sum;
        }
    }
    for (n, row) in result.into_iter().enumerate() {
        dest[n][..row.len()].copy_from_slice(&row);
    }
}

/// The image of the curve `p` under the inversion in the circle with centre
/// `(cx, cy)` and radius `r` (`mirror(GeoConicND)`, `plugInRatPoly` with
/// the same denominator for x and y). The coefficients are trimmed as
/// `PolynomialUtils.coeffMinDeg` trims them, dropping those below the
/// standard precision, each row to its own length. An image of a degree above
/// [`MAX_DEGREE`] is undefined.
pub(crate) fn invert(p: &[Vec<f64>], cx: f64, cy: f64, r: f64) -> Option<Coefficients> {
    let px = [
        [cx * cx * cx + cx * cy * cy - cx * r * r, -2.0 * cx * cy, cx],
        [-2.0 * cx * cx + r * r, 0.0, 0.0],
        [cx, 0.0, 0.0],
    ];
    let py = [
        [
            cx * cx * cy + cy * cy * cy - cy * r * r,
            -2.0 * cy * cy + r * r,
            cy,
        ],
        [-2.0 * cx * cy, 0.0, 0.0],
        [cy, 0.0, 0.0],
    ];
    let q = [
        [cx * cx + cy * cy, -2.0 * cy, 1.0],
        [-2.0 * cx, 0.0, 0.0],
        [1.0, 0.0, 0.0],
    ];
    let common = total_degree(p);
    if 2 * common > MAX_DEGREE as usize {
        return None;
    }
    let deg_x = p.len().checked_sub(1)?;
    let deg_y = p.iter().map(Vec::len).max()?.checked_sub(1)?;
    let size = 2 * (deg_x + deg_y) + 1;
    let zero = || vec![vec![0.0; size]; size];
    let (mut new, mut tmp, mut rat_y) = (zero(), zero(), zero());
    let mut new_deg = (0, 0);
    for x in (0..p.len()).rev() {
        let mut tmp_deg = (0, 0);
        rat_y[0][0] = 1.0;
        let mut rat_deg = (0, 0);
        // A row above the total degree adds nothing but is still multiplied.
        let start = common.checked_sub(x);
        for y in start.into_iter().flat_map(|start| (0..=start).rev()) {
            let start = common - x;
            if y == start {
                if let Some(&v) = p[x].get(y) {
                    tmp[0][0] += v;
                }
            } else {
                poly_mult(&mut rat_y, &q, rat_deg);
                rat_deg = (rat_deg.0 + 2, rat_deg.1 + 2);
                if let Some(&v) = p[x].get(y) {
                    for i in 0..=rat_deg.0 {
                        for j in 0..=rat_deg.1 {
                            tmp[i][j] += v * rat_y[i][j];
                            if y == 0 {
                                rat_y[i][j] = 0.0;
                            }
                        }
                    }
                }
                tmp_deg = (tmp_deg.0.max(rat_deg.0), tmp_deg.1.max(rat_deg.1));
            }
            if y > 0 {
                poly_mult(&mut tmp, &py, tmp_deg);
                tmp_deg = (tmp_deg.0 + 2, tmp_deg.1 + 2);
            }
        }
        for i in 0..=tmp_deg.0 {
            for j in 0..=tmp_deg.1 {
                new[i][j] += tmp[i][j];
                tmp[i][j] = 0.0;
            }
        }
        new_deg = (new_deg.0.max(tmp_deg.0), new_deg.1.max(tmp_deg.1));
        if x > 0 {
            poly_mult(&mut new, &px, new_deg);
            new_deg = (new_deg.0 + 2, new_deg.1 + 2);
        }
    }
    // `coeffMinDeg`: each row ends at its last coefficient above the
    // standard precision, a row with none below the last such row is `[0]`.
    let significant = |v: f64| !(-STANDARD_PRECISION < v && v < STANDARD_PRECISION);
    let rows = new
        .iter()
        .rposition(|row| row.iter().any(|&v| significant(v)))
        .map_or(1, |i| i + 1);
    new.truncate(rows);
    for row in &mut new {
        let len = row
            .iter()
            .rposition(|&v| significant(v))
            .map_or(1, |j| j + 1);
        row.truncate(len);
        for v in row.iter_mut() {
            if !significant(*v) {
                *v = 0.0;
            }
        }
    }
    Some(new)
}

/// The point of the source an image point comes from, as affine forms
/// `[a, b, e]` of the image coordinates: `x = a X + b Y + e`.
fn inverse(c: &Construction, map: ImplicitMap) -> Option<[[f64; 3]; 2]> {
    match map {
        ImplicitMap::Translate { by } => match c.value(by) {
            Value::Vector { x, y } => Some([[1.0, 0.0, -x], [0.0, 1.0, -y]]),
            _ => None,
        },
        ImplicitMap::Invert { .. } => None,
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

/// The equation of an inversion image (`setExpression`): the constant, then
/// `c * (y^j * x^i)` by rising powers of x and, within them, of y, without
/// the zero terms and the unit factors, ` = 0`. The numbers have all their
/// digits (`StringTemplate.xmlTemplate`).
pub(crate) fn inversion_equation(c: &Construction, id: Id) -> Option<String> {
    let crate::Def::ImplicitCurve(index) = c.def(id) else {
        return None;
    };
    if !matches!(
        c.implicit_curves[index as usize].1.source,
        Source::Transform {
            map: ImplicitMap::Invert { .. },
            ..
        }
    ) {
        return None;
    }
    let p = c.implicit_coefficients(id)?;
    let number = |v: f64| {
        let text = shortest_with_even_ties(v);
        text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
    };
    let power = |name: &str, n: usize| match n {
        0 => None,
        1 => Some(name.to_owned()),
        _ => Some(format!("{name}^({n})")),
    };
    let mut terms = Vec::new();
    for (i, row) in p.iter().enumerate() {
        for (j, &v) in row.iter().enumerate() {
            if v == 0.0 {
                continue;
            }
            let product = match (power("y", j), power("x", i)) {
                (None, None) => None,
                (Some(y), None) => Some(y),
                (None, Some(x)) => Some(x),
                (Some(y), Some(x)) => Some(format!("({y} * {x})")),
            };
            terms.push(match product {
                None => number(v),
                Some(product) if v == 1.0 => product,
                Some(product) => format!("({} * {product})", number(v)),
            });
        }
    }
    if terms.is_empty() {
        terms.push("0".into());
    }
    Some(format!("{} = 0", terms.join(" + ")))
}

/// The shortest digits that read back as `v`, as `{:?}` writes them, but
/// with the even last digit when the binary value lies exactly halfway
/// between two such digit strings (`1478.00445556640625` prints as
/// `1478.0044555664062`, as the reference's XML template does).
fn shortest_with_even_ties(v: f64) -> String {
    let text = format!("{v:?}");
    if !v.is_finite() || text.contains('e') {
        return text;
    }
    let Some(last) = text.bytes().last().filter(u8::is_ascii_digit) else {
        return text;
    };
    if (last - b'0').is_multiple_of(2) {
        return text;
    }
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let significant = digits.trim_start_matches('0').len();
    let exact = format!("{:.80e}", v.abs());
    let mantissa: String = exact
        .split('e')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let tail = mantissa.get(significant..).unwrap_or_default();
    let tie = tail.starts_with('5') && tail[1..].bytes().all(|d| d == b'0');
    if !tie {
        return text;
    }
    let mut even = text.into_bytes();
    let end = even.len() - 1;
    // The written digit is the rounded-up one exactly when the truncated
    // digits end one below it.
    if mantissa.as_bytes().get(significant - 1) == Some(&(last - 1)) {
        even[end] = last - 1;
    }
    String::from_utf8(even).unwrap_or_default()
}

/// Whether `id` is such an image, which prints no equation in its input
/// form (the reference's image has no definition to print).
pub(crate) fn is_image(c: &Construction, id: Id) -> bool {
    matches!(
        c.def(id),
        crate::Def::ImplicitCurve(index)
            if matches!(
                c.implicit_curves[index as usize].1.source,
                Source::Transform { map, .. } if !matches!(map, ImplicitMap::Invert { .. })
            )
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

    /// The inversion of `x^4 + y^4 = 16` in the circle of radius 2 about
    /// (1, 0) passes through the image (5, 0) of the curve's point (2, 0),
    /// and its equation prints.
    #[test]
    fn the_inversion_expands_the_rational_substitution() {
        let mut c = load("k = Circle((1, 0), 2)\nm: x^4 + y^4 = 16\n").unwrap();
        exec(&mut c, "a = Reflect(m, k)").unwrap();
        let a = c.id("a").unwrap();
        let p = c.implicit_coefficients(a).unwrap().to_vec();
        // A point of m, (2, 0), maps to (1 + 4 / 1, 0) = (5, 0).
        let eval = |x: f64, y: f64| {
            p.iter().enumerate().fold(0.0, |sum, (i, row)| {
                sum + row
                    .iter()
                    .enumerate()
                    .fold(0.0, |s, (j, v)| s + v * x.powi(i as i32) * y.powi(j as i32))
            })
        };
        assert!(
            eval(5.0, 0.0).abs() < 1e-6 * p[0][0].abs().max(1.0),
            "{p:?}"
        );
        assert!(eval(1.0, 4.0).abs() > 1.0);
        assert!(!c.formatted_equation(a).unwrap().is_empty());
        assert_eq!(c.construction_source(a), Some("Reflect(m, k)"));
    }

    #[test]
    fn a_number_halfway_between_two_shortest_forms_takes_the_even_digit() {
        assert_eq!(
            super::shortest_with_even_ties(24_215_625.0 / 16_384.0),
            "1478.0044555664062"
        );
        assert_eq!(
            super::shortest_with_even_ties(-39_309_081.0 / 16_384.0),
            "-2399.2359008789062"
        );
        assert_eq!(
            super::shortest_with_even_ties(378.105_503_141_880_04),
            "378.10550314188004"
        );
        assert_eq!(super::shortest_with_even_ties(0.1), "0.1");
        assert_eq!(super::shortest_with_even_ties(7.0), "7.0");
    }
}
