// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTransformation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMirror.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Transform.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The image of one function or curve under `Translate`, `Rotate`,
//! `Mirror` (`Reflect`), `Shear` and `Stretch`, and of one polygon or
//! polyline under the inversion in a circle.
//!
//! `AlgoTransformation` maps such an object as it maps the element of a
//! list (`getResultTemplate`, `setOutGeo`): a function stays a function
//! under a translation and a mirror in a point and is the curve of its
//! graph otherwise (`toGeoCurveCartesian`); `AlgoMirror` in a circle makes
//! a curve of a polygon or a polyline (an arc of a ray is
//! [`crate::algo::arc`]'s). A vector is not
//! `ConicMirrorable`: `CmdMirror` rejects it, though the element of a list
//! is left undefined. The list transformations of [`crate::expr`] map these
//! elements already, so the image is the only element of the image of the
//! one-element list, and the line as typed stays the definition the object
//! prints and saves.
//!
//! A polygon or a polyline with named vertices under an affine map is
//! rebuilt from the images of its points elsewhere (`Transform.transform`);
//! an inversion is not affine, so the polygon and the polyline come here.

use super::split_call;
use crate::{Construction, Id, Kind};

/// The commands this module reads.
const COMMANDS: &[&str] = &[
    "Translate",
    "Rotate",
    "Mirror",
    "Reflect",
    "Shear",
    "Stretch",
];

/// Whether `rhs` is a transformation of one function or curve that
/// [`define`] maps (the image of a polygon or a polyline under an inversion
/// is handled by [`define`] too).
pub(super) fn names_image(c: &Construction, rhs: &str) -> bool {
    let Some((command, args)) = split_call(rhs) else {
        return false;
    };
    if !COMMANDS.contains(&command) {
        return false;
    }
    let Some(&source) = args.first() else {
        return false;
    };
    let Some(kind) = c.id(source.trim()).map(|id| c.kind(id)) else {
        return false;
    };
    let inverts = matches!(command, "Mirror" | "Reflect")
        && matches!(args.get(1..), Some([mirror])
            if c.id(mirror.trim()).is_some_and(|m| matches!(c.kind(m), Kind::Circle | Kind::Conic)));
    match kind {
        Kind::Function | Kind::Curve => true,
        Kind::Polygon | Kind::PolyLine => inverts,
        _ => false,
    }
}

/// A labelled function can also be the result of a command that keeps its
/// source a function, as in `g(x) = Translate(f, u)`.
pub(super) fn define_function(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (command, args) = split_call(rhs)?;
    let [source, target] = args.as_slice() else {
        return None;
    };
    if c.kind(c.id(source.trim())?) != Kind::Function {
        return None;
    }
    match command {
        "Translate" => define(c, name, rhs),
        "Mirror" | "Reflect" if c.kind(c.id(target.trim())?) == Kind::Point => define(c, name, rhs),
        _ => None,
    }
}

/// Defines `name = rhs` when `rhs` transforms one object this module maps;
/// `None` leaves the line to the other readers.
pub(super) fn define(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (command, args) = split_call(rhs)?;
    if !COMMANDS.contains(&command) {
        return None;
    }
    let (&source, rest) = args.split_first()?;
    let source = source.trim();
    let kind = c.kind(c.id(source)?);
    let inverts = matches!(command, "Mirror" | "Reflect")
        && matches!(rest, [mirror] if c.id(mirror.trim()).is_some_and(|m| matches!(c.kind(m), Kind::Circle | Kind::Conic)));
    let maps = match kind {
        Kind::Function | Kind::Curve => true,
        Kind::Polygon | Kind::PolyLine => inverts,
        _ => false,
    };
    if !maps {
        return None;
    }
    let mut call = format!("Element({command}({{{source}}}");
    for arg in rest {
        call.push_str(", ");
        call.push_str(arg.trim());
    }
    call.push_str("), 1)");
    let start = c.checkpoint();
    Some(match crate::expr::define(c, name, &call, false) {
        Ok(id) => {
            c.remember_construction_source(id, rhs);
            Ok(Some(id))
        }
        Err(error) => {
            c.discard_since(start);
            Err(error)
        }
    })
}

#[cfg(test)]
mod tests {
    use crate::script::{exec, load};
    use crate::{Kind, Value};

    const BASE: &str = "A = (1, 2)\nB = (3, 1)\nu = Vector((1, 1))\nl = Line(A, B)\n\
                        c = Circle((0, 0), 3)\nf(x) = x^2\n\
                        cu = Curve(cos(t), sin(t), t, 0, 3)\n";

    fn run(line: &str) -> crate::Construction {
        let mut c = load(BASE).unwrap();
        exec(&mut c, line).unwrap();
        c
    }

    fn kind(c: &crate::Construction, label: &str) -> Kind {
        c.kind(c.id(label).unwrap())
    }

    #[test]
    fn a_function_stays_a_function_under_a_translation_and_a_point_mirror() {
        for line in [
            "g = Translate(f, u)",
            "g = Reflect(f, A)",
            "g = Mirror(f, A)",
        ] {
            let c = run(line);
            assert_eq!(kind(&c, "g"), Kind::Function, "{line}");
            assert_eq!(c.construction_source(c.id("g").unwrap()), Some(&line[4..]));
        }
        let c = run("g = Translate(f, u)");
        let g = c.id("g").unwrap();
        // f(x - 1) + 1 at x = 3
        assert!((c.function_value(g, 3.0).unwrap() - 5.0).abs() < 1e-12);
        let mut c = run("g = Reflect(f, A)");
        let g = c.id("g").unwrap();
        // 2 * 2 - f(2 - x) at x = 0
        assert!((c.function_value(g, 0.0).unwrap()).abs() < 1e-12);
        // the image follows the mirror: 2 * 3 - f(4 - x) at x = 1
        c.move_point(c.id("A").unwrap(), 2.0, 3.0).unwrap();
        assert!((c.function_value(g, 1.0).unwrap() + 3.0).abs() < 1e-12);
    }

    #[test]
    fn a_function_is_the_curve_of_its_graph_under_the_other_maps() {
        for line in [
            "g = Reflect(f, l)",
            "g = Rotate(f, 90°, A)",
            "g = Reflect(f, c)",
            "g = Shear(f, l, 2)",
            "g = Stretch(f, l, 2)",
        ] {
            let c = run(line);
            assert_eq!(kind(&c, "g"), Kind::Curve, "{line}");
        }
    }

    /// The axes are no objects of the construction, but mirrors like others.
    #[test]
    fn a_function_and_a_curve_are_mirrored_at_an_axis() {
        for source in ["f", "cu"] {
            for (axis, x, y) in [("xAxis", 1.0, -1.0), ("yAxis", -1.0, 1.0)] {
                let mut c = run(&format!("g = Reflect({source}, {axis})"));
                assert_eq!(kind(&c, "g"), Kind::Curve, "{source} {axis}");
                let before = format!("P = {source}(0.5)");
                let points = if source == "f" {
                    "P = (0.5, f(0.5))"
                } else {
                    &before
                };
                exec(&mut c, points).unwrap();
                exec(&mut c, "Q = g(0.5)").unwrap();
                let at = |label| match c.value(c.id(label).unwrap()) {
                    Value::Point { x, y } => (x, y),
                    value => panic!("{value:?}"),
                };
                let ((px, py), (qx, qy)) = (at("P"), at("Q"));
                assert!((qx - x * px).abs() < 1e-12, "{source} {axis}");
                assert!((qy - y * py).abs() < 1e-12, "{source} {axis}");
            }
        }
    }

    #[test]
    fn a_curve_is_mapped_by_every_transformation() {
        for line in [
            "g = Translate(cu, u)",
            "g = Reflect(cu, A)",
            "g = Reflect(cu, l)",
            "g = Rotate(cu, 90°, A)",
            "g = Reflect(cu, c)",
        ] {
            let c = run(line);
            assert_eq!(kind(&c, "g"), Kind::Curve, "{line}");
            assert_eq!(
                c.value(c.id("g").unwrap()),
                Value::Curve {
                    start: 0.0,
                    end: 3.0
                },
                "{line}"
            );
        }
    }

    #[test]
    fn the_inversion_makes_curves_of_polygons_and_an_arc_of_a_ray() {
        let mut c = load(BASE).unwrap();
        for line in [
            "p = Polygon((1, 0), (2, 0), (1, 1))",
            "q = PolyLine((1, 0), (2, 1), (3, 0))",
            "r = Ray((1, 1), (2, 1))",
            "v = Vector((1, 1), (2, 1))",
            "p' = Reflect(p, c)",
            "q' = Reflect(q, c)",
            "r' = Reflect(r, c)",
        ] {
            exec(&mut c, line).unwrap();
        }
        assert_eq!(kind(&c, "p'"), Kind::Curve);
        assert_eq!(kind(&c, "q'"), Kind::Curve);
        assert_eq!(kind(&c, "r'"), Kind::Arc);
        // `CmdMirror`: a vector is not `ConicMirrorable`
        assert!(exec(&mut c, "v' = Reflect(v, c)").is_err());
        assert!(c.id("v'").is_none());
        // a closed polyline of three sides, a polyline of two
        let bounds = |label| c.value(c.id(label).unwrap());
        assert_eq!(
            bounds("p'"),
            Value::Curve {
                start: 0.0,
                end: 3.0
            }
        );
        assert_eq!(
            bounds("q'"),
            Value::Curve {
                start: 0.0,
                end: 2.0
            }
        );
    }

    #[test]
    fn other_objects_are_left_to_the_geometry_commands() {
        let c = run("P = Reflect(A, l)");
        assert_eq!(kind(&c, "P"), Kind::Point);
        assert_eq!(c.construction_source(c.id("P").unwrap()), None);
        let mut c = load(BASE).unwrap();
        assert!(exec(&mut c, "g = Translate(f)").is_err());
        assert!(c.id("g").is_none());
    }
}
