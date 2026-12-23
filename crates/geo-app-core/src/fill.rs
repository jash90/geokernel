// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoConicPart.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocusND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Interior fills: which objects have one (`isFillable`), the fill in
//! effect for an object, and the opacity it paints with.

use crate::hatching::Pattern;
pub use geo_import::export::FillImage;
use geo_import::export::ObjectStyle;
use geo_kernel::expr::Element;
use geo_kernel::kernel::appearance::FillStyle;
use geo_kernel::{Construction, Id, Kind};

/// The fill in effect for an object: what a dialog edited, else what its
/// file saved, else the defaults of `GeoElement`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fill {
    pub pattern: Pattern,
    /// `hatchingAngle`, in degrees.
    pub angle: i32,
    /// `hatchingDistance`, in pixels.
    pub distance: i32,
    /// `fillSymbol`.
    pub symbol: Option<String>,
    /// `inverseFill`.
    pub inverse: bool,
    /// The picture the object holds, which the image fill paints.
    pub image: Option<FillImage>,
    /// The name a command gave that picture (`FillStyle::image`).
    pub image_name: Option<String>,
}

impl Fill {
    pub const DEFAULT_ANGLE: i32 = 45;
    pub const DEFAULT_DISTANCE: i32 = 10;

    /// Whether the window paints the region with `opacity` (`isFilled`).
    pub fn paints(&self, opacity: f64) -> bool {
        self.pattern.is_hatch() || opacity > 0.0
    }
}

fn kind_fillable(kind: Kind) -> bool {
    use geo_kernel::Kind as K;
    // `GeoPolygon`, `GeoNumeric` of an angle, `GeoConic` (a part inherits
    // it), `GeoCurveCartesian`, `GeoLocusND` and `GeoPieChart`, which
    // overrides `isFillable` to true. A function of x is fillable only as
    // an inequality, which has its own kind here.
    matches!(
        kind,
        K::Polygon
            | K::Angle
            | K::Circle
            | K::Conic
            | K::Arc
            | K::Sector
            | K::Curve
            | K::Locus
            | K::PieChart
    )
}

/// `GeoList.isFillable`: some element is fillable and not every element is
/// named. A named element is drawn as its own object; a command inside the
/// list makes an internal one, which has no name.
fn list_fillable(c: &Construction, id: Id) -> bool {
    let Some(list) = c.elements(id) else {
        return false;
    };
    (0..list.len()).any(|k| {
        matches!(list.get(k), Some(Element::Value(kind, _)) if kind_fillable(kind))
            && list
                .object(k)
                .is_none_or(|object| crate::scriptlog::is_internal(c, object))
    })
}

/// A chart or an area: a number the view draws that is no slider
/// (`GeoNumeric.isFillable`, a drawn number with a drawing algorithm).
pub fn is_drawn_number(c: &Construction, id: Id) -> bool {
    use geo_kernel::algo::measure::MeasureDef;
    use geo_kernel::Def;
    c.kind(id) == Kind::Number
        && (c.is_function_area(id)
            || matches!(
                c.def(id),
                Def::Measure(MeasureDef::Slope(_)) | Def::Chart(_)
            ))
}

/// Whether the dialog offers a fill to `id` (`GeoElement.isFillable`).
pub fn is_fillable(c: &Construction, id: Id) -> bool {
    match c.kind(id) {
        Kind::List => list_fillable(c, id),
        Kind::Number => is_drawn_number(c, id),
        // `GeoFunctionNVar.isFillable`: a function of two variables, drawn
        // here as the region of an inequality
        Kind::FunctionNVar => c.is_plane_inequality(id),
        // `GeoFunction.isFillable`: an inequality of one variable, drawn
        // as bands only when the axis display is off.
        Kind::Function => match c.line_inequality(id) {
            Some(false) => {
                crate::properties::file_tag(c, None, id, "showOnAxis", "val") != Some("true")
            }
            Some(true) => true,
            None => false,
        },
        kind => kind_fillable(kind),
    }
}

/// Whether the dialog offers inverse filling to `id` (`isInverseFillable`).
pub fn is_inverse_fillable(c: &Construction, id: Id) -> bool {
    use geo_kernel::Kind as K;
    if matches!(c.kind(id), K::Function | K::FunctionNVar) {
        return is_fillable(c, id);
    }
    matches!(
        c.kind(id),
        K::Polygon | K::Circle | K::Conic | K::Curve | K::Locus
    )
}

/// The numbers the view draws as an area (`EuclidianDraw.newDrawable`),
/// beside the charts.
const DRAWN_NUMBERS: [&str; 9] = [
    "Integral",
    "NIntegral",
    "IntegralBetween",
    "LowerSum",
    "UpperSum",
    "LeftSum",
    "RectangleSum",
    "TrapezoidalSum",
    "Slope",
];

/// `GeoElement.isFillable`: what a command takes as an object to fill.
/// `definition` is the line that makes the object.
pub fn takes_fill(c: &Construction, id: Id, definition: &str) -> bool {
    use geo_kernel::Kind as K;
    match c.kind(id) {
        // `GeoNumeric.isFillable`: a drawn number that is no slider.
        K::Number => {
            matches!(c.def(id), geo_kernel::Def::Chart(_))
                || geo_kernel::script::split_call(definition)
                    .is_some_and(|(name, _)| DRAWN_NUMBERS.contains(&name))
        }
        K::Button | K::Image | K::PieChart | K::FunctionNVar => true,
        K::Point => c.turtle(id).is_some(),
        _ => is_fillable(c, id),
    }
}

/// The picture `id` holds (`getFillImage`), whatever its fill shows.
pub fn image(c: &Construction, saved: Option<&ObjectStyle>, id: Id) -> Option<FillImage> {
    let appearance = c.appearance(id);
    let edited = appearance
        .fill
        .as_ref()
        .and_then(|fill| fill.image.as_ref());
    let snapshot = || {
        appearance
            .saved_fill
            .as_ref()?
            .style
            .as_ref()?
            .image
            .as_ref()
    };
    match edited.or_else(|| saved.is_none().then(snapshot).flatten()) {
        Some(name) if name.starts_with(FillImage::INTERNAL_ROOT) => {
            Some(FillImage::Internal(name.clone()))
        }
        Some(name) => c.image_asset(name).cloned().map(FillImage::Raster),
        None => saved_image(saved?, c.kind(id)),
    }
}

/// A button may carry only a file tag, without an object colour image.
pub(crate) fn saved_image(style: &ObjectStyle, kind: Kind) -> Option<FillImage> {
    if kind == Kind::Button {
        if let Some((Kind::Button, name)) = &style.widget_icon_path {
            return Some(FillImage::Internal(name.clone()));
        }
        if let Some((Kind::Button, asset)) = &style.widget_icon {
            return Some(FillImage::Raster(asset.clone()));
        }
    }
    style.fill.as_ref()?.image.clone()
}

/// The fill in effect for `id`, or `None` when it cannot be filled.
/// `presentation` is what its file saved.
pub fn fill(c: &Construction, presentation: Option<&ObjectStyle>, id: Id) -> Option<Fill> {
    if !is_fillable(c, id) {
        return None;
    }
    let appearance = c.appearance(id);
    let edited: Option<&FillStyle> = appearance.fill.as_ref().or_else(|| {
        if presentation.is_none() {
            appearance.saved_fill.as_ref()?.style.as_ref()
        } else {
            None
        }
    });
    let saved: Option<&geo_import::export::Fill> =
        presentation.and_then(|style| style.fill.as_deref());
    let pattern = edited.map_or_else(|| saved.map_or(0, |fill| fill.pattern), |fill| fill.pattern);
    Some(Fill {
        pattern: Pattern::from_code(pattern)?,
        angle: edited
            .and_then(|fill| fill.hatch)
            .or_else(|| saved.and_then(|fill| fill.hatch))
            .map_or(Fill::DEFAULT_ANGLE, |hatch| hatch[0]),
        distance: edited
            .and_then(|fill| fill.hatch)
            .or_else(|| saved.and_then(|fill| fill.hatch))
            .map_or(Fill::DEFAULT_DISTANCE, |hatch| hatch[1]),
        symbol: edited
            .and_then(|fill| fill.symbol.clone())
            .or_else(|| saved.and_then(|fill| fill.symbol.clone())),
        inverse: edited
            .and_then(|fill| fill.inverse)
            .or_else(|| saved.and_then(|fill| fill.inverse))
            .unwrap_or(false),
        image: image(c, presentation, id),
        image_name: edited.and_then(|fill| fill.image.clone()),
    })
}

/// The opacity of the interior fill (`getAlphaValue`): its dynamic channel,
/// a dialog edit, the value the file saved, else the default of the kind.
pub fn opacity(c: &Construction, saved: Option<&ObjectStyle>, id: Id) -> f64 {
    if let Some(alpha) = c.dynamic_fill_opacity(id) {
        return alpha;
    }
    c.appearance(id)
        .fill_opacity
        .or_else(|| saved.and_then(|style| style.alpha))
        .unwrap_or_else(|| crate::style::fill_opacity(c, id))
        .clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn construction() -> Construction {
        geo_kernel::script::load(
            "A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)\ns = Segment(A, B)\n\
             k = Circle(A, B)\ne = Ellipse(A, C, B)\narc = CircularArc(A, B, C)\n\
             sector = CircularSector(A, B, C)\nα = Angle(B, A, C)\nf(x) = x^2\n\
             loop = Curve(cos(u), sin(u), u, 0, 2π)\n\
             k1 = Circle((1, 1), 0.5)\nk2 = Circle((3, 1), 0.5)\nL = Dilate({k1, k2}, 1)\n\
             M = {k, e}\nN = {1, 2}\n",
        )
        .unwrap()
    }

    fn fillable(c: &Construction, label: &str) -> bool {
        is_fillable(c, c.id(label).unwrap())
    }

    #[test]
    fn the_fillable_kinds_follow_the_reference() {
        let c = construction();
        for label in [
            "q", "s", "k", "e", "arc", "sector", "α", "f", "loop", "L", "M", "N", "A",
        ] {
            assert_eq!(
                fillable(&c, label),
                matches!(
                    label,
                    "q" | "k" | "e" | "arc" | "sector" | "α" | "loop" | "L"
                ),
                "{label}"
            );
        }
        for label in ["q", "k", "e", "loop", "sector", "α", "L"] {
            assert_eq!(
                is_inverse_fillable(&c, c.id(label).unwrap()),
                matches!(label, "q" | "k" | "e" | "loop"),
                "{label}"
            );
        }
    }

    #[test]
    fn the_effective_fill_takes_the_edit_then_the_file_then_the_defaults() {
        use geo_kernel::kernel::appearance::FillStyle;
        let mut c = construction();
        let q = c.id("q").unwrap();
        let saved = |pattern: u8, hatch: Option<[i32; 2]>, symbol: Option<&str>, inverse: bool| {
            Some(ObjectStyle {
                fill: Some(Box::new(geo_import::export::Fill {
                    pattern,
                    hatch,
                    symbol: symbol.map(str::to_owned),
                    inverse: Some(inverse),
                    image: None,
                    image_name: None,
                })),
                ..Default::default()
            })
        };
        // A plain polygon: the defaults.
        assert_eq!(
            fill(&c, None, q),
            Some(Fill {
                pattern: Pattern::Standard,
                angle: 45,
                distance: 10,
                symbol: None,
                inverse: false,
                image: None,
                image_name: None,
            })
        );
        // What the file saved.
        let file = saved(5, Some([30, 12]), None, true);
        assert_eq!(
            fill(&c, file.as_ref(), q),
            Some(Fill {
                pattern: Pattern::Honeycomb,
                angle: 30,
                distance: 12,
                symbol: None,
                inverse: true,
                image: None,
                image_name: None,
            })
        );
        // A dialog edit changes what it names: the type, and the symbol a
        // pattern of symbols starts with (`updateGeoFillType`). The angle,
        // the distance and the inversion the file saved stay in effect.
        let mut appearance = c.appearance(q).clone();
        appearance.fill = Some(FillStyle {
            pattern: 8,
            hatch: None,
            symbol: Some("$".into()),
            inverse: None,
            image: None,
        });
        c.set_appearance(q, appearance).unwrap();
        assert_eq!(
            fill(&c, file.as_ref(), q),
            Some(Fill {
                pattern: Pattern::Symbols,
                angle: 30,
                distance: 12,
                symbol: Some("$".into()),
                inverse: true,
                image: None,
                image_name: None,
            })
        );
        // An image is no hatch: it shows with an opacity only.
        let image = fill(&c, saved(9, None, None, false).as_ref(), c.id("k").unwrap()).unwrap();
        assert_eq!(image.pattern, Pattern::Image);
        assert!(!image.paints(0.0) && image.paints(0.5));
        // Objects that cannot be filled.
        assert!(fill(&c, None, c.id("s").unwrap()).is_none());
        assert!(fill(&c, None, c.id("f").unwrap()).is_none());
        assert!(fill(&c, None, c.id("N").unwrap()).is_none());
    }

    #[test]
    fn the_opacity_takes_the_edit_then_the_file_then_the_default() {
        use geo_kernel::script::load;
        let c =
            load("A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)\nk = Circle(A, B)\n")
                .unwrap();
        let (q, k) = (c.id("q").unwrap(), c.id("k").unwrap());
        assert_eq!(opacity(&c, None, q), crate::style::FILL_OPACITY);
        assert_eq!(opacity(&c, None, k), 0.0);
        let file = ObjectStyle {
            alpha: Some(0.5),
            ..Default::default()
        };
        assert_eq!(opacity(&c, Some(&file), q), 0.5);
        assert_eq!(opacity(&c, Some(&file), k), 0.5);
    }
}
