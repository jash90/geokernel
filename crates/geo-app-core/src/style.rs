//! How objects look: their colour, the colours of their algebra marker and
//! the geometry of an angle's sector. No drawing calls.

use crate::geom::Rgba;
use crate::palette;
use geo_kernel::algo::measure::MeasureDef;
use geo_kernel::algo::point::CoordMode;
use geo_kernel::algo::polygon::PolygonDef;
pub use geo_kernel::kernel::appearance::default_line_opacity as line_opacity;
use geo_kernel::kernel::appearance::{default_point_size, DEPENDENT_POINT_SIZE, FREE_POINT_SIZE};
use geo_kernel::kernel::{Construction, Def, Id, Kind, Value};

/// The element tag a caption from a text is kept in when the properties
/// window chose it.
pub const DYNAMIC_CAPTION: &str = "dynamicCaption";

fn caption_source<'a>(
    c: &'a Construction,
    saved: Option<&'a geo_import::export::ObjectStyle>,
    id: Id,
) -> Option<&'a str> {
    match c.appearance(id).file_tags.get(DYNAMIC_CAPTION) {
        Some(edit) => edit
            .iter()
            .find(|(key, _)| key == "val")
            .map(|(_, val)| val.as_str()),
        None => saved?.dynamic_caption.as_deref(),
    }
}

/// Whether the caption is enabled, including the blank chooser entry.
pub(crate) fn uses_dynamic_caption(
    c: &Construction,
    saved: Option<&geo_import::export::ObjectStyle>,
    id: Id,
) -> bool {
    caption_source(c, saved, id).is_some_and(|name| {
        name.is_empty() || c.id(name).is_some_and(|text| c.kind(text) == Kind::Text)
    })
}

/// The name of the text whose content is the caption of `id`
/// (`<dynamicCaption>`): the edit of the window over what the file saved
/// (`saved`); a text that is gone is none.
pub fn dynamic_caption<'a>(
    c: &'a Construction,
    saved: Option<&'a geo_import::export::ObjectStyle>,
    id: Id,
) -> Option<&'a str> {
    let name = caption_source(c, saved, id)?;
    c.id(name)
        .is_some_and(|text| c.kind(text) == Kind::Text)
        .then_some(name)
}

/// The drawn radius of a free point, in points (point size 5).
pub const FREE_POINT_RADIUS: f32 = FREE_POINT_SIZE as f32;

/// The drawn radius of a dependent point, in points (point size 4).
pub const DEPENDENT_POINT_RADIUS: f64 = DEPENDENT_POINT_SIZE as f64;

/// The radius the point `id` is drawn with, in points (`DrawPoint`: the
/// point size of its style, kept to 1 to 9, else the default of a free or
/// a dependent point). `imported` is the point size a loaded file kept for
/// it.
#[inline]
pub fn point_radius(c: &Construction, imported: Option<i32>, id: Id) -> f64 {
    f64::from(
        c.appearance(id)
            .point_size
            .or(imported)
            .unwrap_or_else(|| default_point_size(c, id))
            .clamp(1, 9),
    )
}

/// Whether `def` is a point the pointer drags along a path or in a region.
fn is_bound(def: Def) -> bool {
    use geo_kernel::algo::path::PathDef;
    matches!(
        def,
        Def::Path(PathDef::On { .. } | PathDef::OnParam { .. } | PathDef::InRegion { .. })
    )
}

/// How strongly the inside of a polygon and the sector of an angle are
/// tinted with the object's colour. In double precision, so that a file
/// gets the decimal `0.1` and not a widened 32-bit value.
pub const FILL_OPACITY: f64 = 0.1;

/// The default fill opacity saved for a canvas object, 0 for an outline.
pub fn fill_opacity(c: &Construction, id: Id) -> f64 {
    let appearance = c.appearance(id);
    appearance
        .fill_opacity
        .or_else(|| appearance.saved_fill.as_ref()?.opacity)
        .unwrap_or_else(|| default_fill_opacity(c, id))
}

/// The opacity an object of the type of `id` is made with.
pub fn default_fill_opacity(c: &Construction, id: Id) -> f64 {
    match c.kind(id) {
        Kind::List => {
            use geo_kernel::expr::Element;
            let Some(mut list) = c.elements(id) else {
                return -1.0;
            };
            loop {
                if let Some(alpha) = list
                    .object_at(0)
                    .and_then(|item| c.appearance(item).fill_opacity)
                {
                    return alpha;
                }
                match list.get(0) {
                    Some(Element::List(nested)) => list = nested,
                    Some(Element::Value(kind, _)) => return class_fill_opacity(kind),
                    Some(Element::Text(_)) => return 0.0,
                    None => return -1.0,
                }
            }
        }
        Kind::Function if c.is_boolean_function(id) => 0.25,
        Kind::FunctionNVar if c.is_plane_inequality(id) => 0.25,
        Kind::Sector if c.drawing_style(id).sector_outline_only => 0.0,
        // GeoNumeric receives the float DEFAULT_NUMBER_ALPHA on its
        // first drawing, before there has been a file or a style edit.
        Kind::Number if c.is_drawn_number(id) => f64::from(0.1_f32),
        kind => class_fill_opacity(kind),
    }
}

fn class_fill_opacity(kind: Kind) -> f64 {
    match kind {
        // `DEFAULT_NUMBER_ALPHA` of a slider.
        Kind::Polygon | Kind::Angle | Kind::Sector | Kind::Number => FILL_OPACITY,
        Kind::FunctionNVar => 0.75,
        Kind::Image | Kind::PieChart => 1.0,
        _ => 0.0,
    }
}

/// The default colour of an object: blue free points, grey dependent
/// points, green angles, brown polygons and their sides, near-black lines
/// and circles.
///
/// For one object. It looks through every polygon for a segment, so a
/// loop over all objects takes the colours from a [`Palette`] instead.
pub fn color(c: &Construction, id: Id) -> Rgba {
    color_with(c, id)
}

/// A segment the polygon command made with its polygon takes the polygon's
/// colour (`GeoPolygon.createSegment`); one made alone between two of its
/// vertices does not.
fn color_with(c: &Construction, id: Id) -> Rgba {
    if let Some([r, g, b]) = c.drawing_style(id).color {
        return Rgba::from_rgb(r, g, b);
    }
    let def = c.def(id);
    match def.kind() {
        Kind::List | Kind::Angle => palette::ANGLE,
        Kind::Polygon | Kind::Sector => palette::POLYGON,
        Kind::Function if c.is_boolean_function(id) => palette::INEQUALITY,
        Kind::FunctionNVar if c.is_plane_inequality(id) => palette::INEQUALITY,
        Kind::FunctionNVar => palette::FUNCTION_NVAR,
        Kind::Number if c.is_drawn_number(id) => palette::POLYGON,
        Kind::Button => Rgba::from_rgb(255, 255, 255),
        Kind::Point if c.turtle(id).is_some() => palette::CURVE,
        Kind::Point if c.coordinate_mode(id) == Some(CoordMode::Complex) => palette::COMPLEX,
        Kind::Point if def.is_free() => palette::FREE_POINT,
        Kind::Point if is_bound(def) => palette::BOUND_POINT,
        Kind::Point => palette::DEPENDENT_POINT,
        Kind::Segment
            if matches!(def, Def::Polygon(PolygonDef::RegularSide { .. }))
                || c.output_owner(id)
                    .is_some_and(|owner| c.kind(owner) == Kind::Polygon) =>
        {
            palette::POLYGON
        }
        _ => palette::CURVE,
    }
}

thread_local! {
    static SCANNED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Objects this thread has looked through for the sides of polygons so far
/// ([`color`] once per call, [`Sides::of`] once per cache). A frame that
/// takes its colours from a fresh [`Palette`] adds nothing; the frame
/// budget test reads it.
pub fn objects_scanned() -> u64 {
    SCANNED.with(std::cell::Cell::get)
}

fn scanned(n: usize) {
    SCANNED.with(|s| s.set(s.get() + n as u64));
}

/// The sides `(from, to)` of `p` when it is a `Polygon(...)` of three or
/// more vertices; nothing otherwise.
fn polygon_sides(c: &Construction, p: Id) -> impl Iterator<Item = (Id, Id)> + '_ {
    let v: &[Id] = match c.def(p) {
        Def::Polygon(PolygonDef::Polygon(list)) if c.list(list).len() >= 3 => c.list(list),
        _ => &[],
    };
    (0..v.len()).map(move |i| (v[i], v[(i + 1) % v.len()]))
}

/// The state of a document a [`Sides`] was made for: the workbench's count
/// of rebuilt or replaced constructions, and the number of objects.
/// Definitions only change with one of the two, so the sides of the same
/// key are the sides of the construction.
pub type SidesKey = (u64, usize);

/// Every side `(from, to)` of every `Polygon(...)` of a construction, for
/// a [`Palette`]. Depends only on the definitions, so it stays valid until
/// objects are added or the construction is replaced; moves keep it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sides {
    pairs: std::collections::HashSet<(Id, Id)>,
    key: SidesKey,
}

impl Sides {
    /// Made in one pass over the objects and the polygons' vertex lists,
    /// for the document state `key`.
    pub fn of(c: &Construction, key: SidesKey) -> Sides {
        scanned(c.len());
        Sides {
            pairs: c.ids().flat_map(|p| polygon_sides(c, p)).collect(),
            key,
        }
    }

    pub fn contains(&self, a: Id, b: Id) -> bool {
        self.pairs.contains(&(a, b))
    }

    pub fn key(&self) -> SidesKey {
        self.key
    }
}

pub(crate) type ImportedStyles =
    std::collections::HashMap<std::sync::Arc<str>, std::sync::Arc<geo_import::export::ObjectStyle>>;

/// The colours of the objects of a construction (`Workbench::palette`):
/// constant time per object from cached [`Sides`], which are used only
/// when made for the document state the palette is for. A stale cache is
/// never read, in release builds too: the colours then come from the scan
/// of [`color`] (and debug builds stop, as that is a bug).
#[derive(Clone, Copy)]
pub struct Palette<'a> {
    c: &'a Construction,
    sides: Option<&'a Sides>,
    file_styles: Option<&'a ImportedStyles>,
}

impl<'a> Palette<'a> {
    pub fn new(c: &'a Construction, sides: &'a Sides, key: SidesKey) -> Palette<'a> {
        let fresh = sides.key == key && key.1 == c.len();
        debug_assert!(fresh, "polygon sides of {:?} read at {key:?}", sides.key);
        Palette {
            c,
            sides: fresh.then_some(sides),
            file_styles: None,
        }
    }

    pub(crate) fn with_file_styles(mut self, styles: &'a ImportedStyles) -> Self {
        self.file_styles = (!styles.is_empty()).then_some(styles);
        self
    }

    /// Presentation retained from the source file, before any local edits.
    pub fn imported_style(&self, id: Id) -> Option<&'a geo_import::export::ObjectStyle> {
        self.file_styles?.get(self.c.label(id)).map(AsRef::as_ref)
    }

    /// The content of the text that takes the place of the label of `id`:
    /// the text the properties window chose, else the one the file saved.
    pub fn dynamic_caption(&self, id: Id) -> Option<&'a str> {
        let text = caption_source(self.c, self.imported_style(id), id)?;
        if text.is_empty() {
            return Some("");
        }
        let text = self
            .c
            .id(text)
            .filter(|&id| self.c.kind(id) == Kind::Text)?;
        Some(self.c.text(text).unwrap_or_default())
    }

    /// Text fill from a local edit or an imported style. Zero alpha clears it.
    pub fn text_background(&self, id: Id) -> Option<[u8; 4]> {
        self.c
            .appearance(id)
            .text_background
            .or_else(|| self.imported_style(id).and_then(|style| style.background))
            .or_else(|| geo_kernel::kernel::appearance::default_control_background(self.c.kind(id)))
            .filter(|rgba| rgba[3] != 0)
    }

    /// The edited or saved colour, with the usual palette as a fallback.
    pub fn color(&self, id: Id) -> Rgba {
        let base = self.static_color(id);
        self.c
            .dynamic_color(id, [base.r, base.g, base.b])
            .map_or(base, |[r, g, b]| Rgba::from_rgb(r, g, b))
    }

    pub fn static_color(&self, id: Id) -> Rgba {
        let rgb = self
            .c
            .drawing_style(id)
            .color
            .or_else(|| self.imported_style(id).and_then(|style| style.color))
            // A journal snapshot has the saved appearance even when
            // the separate map of imported file styles is absent.
            .or_else(|| self.c.appearance(id).saved_foreground);
        match rgb {
            Some([r, g, b]) => Rgba::from_rgb(r, g, b),
            None => color_with(self.c, id),
        }
    }

    /// Whether the colours come from the cache.
    pub fn cached(&self) -> bool {
        self.sides.is_some()
    }
}

/// `color` laid over white with opacity `alpha`.
pub fn over_white(color: Rgba, alpha: f32) -> Rgba {
    let mix = |v: u8| (255.0 - (255.0 - v as f32) * alpha).round() as u8;
    Rgba::from_rgb(mix(color.r), mix(color.g), mix(color.b))
}

/// The marker of an object's row in the algebra view: a light fill and a
/// darker ring of the object's colour.
pub fn marker(c: &Construction, id: Id) -> (Rgba, Rgba) {
    marker_of(color(c, id))
}

/// [`marker`] for an object of colour `base`.
pub fn marker_of(base: Rgba) -> (Rgba, Rgba) {
    (over_white(base, 0.35), over_white(base, 0.75))
}

/// The three points `A`, `B` (the vertex), `C` of an angle `Angle(A, B, C)`.
pub fn angle_points(c: &Construction, id: Id) -> Option<[(f64, f64); 3]> {
    let Def::Measure(MeasureDef::Angle(a, b, v)) = c.def(id) else {
        return None;
    };
    let p = |id: Id| match c.value(id) {
        Value::Point { x, y } => Some((x, y)),
        _ => None,
    };
    Some([p(a)?, p(b)?, p(v)?])
}

/// The sector of the angle at `b` from the arm `ba` counter-clockwise to `bc`
/// (world coordinates, as the kernel measures it), as a start direction and
/// a sweep in radians on the screen, where y points down.
pub fn sector(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<(f64, f64)> {
    let (ux, uy) = (a.0 - b.0, a.1 - b.1);
    let (vx, vy) = (c.0 - b.0, c.1 - b.1);
    if ux.hypot(uy) == 0.0 || vx.hypot(vy) == 0.0 {
        return None;
    }
    // World y points up; screen y points down, so world counter-clockwise is
    // a negative screen angle.
    let start = (-uy).atan2(ux);
    let mut sweep = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    if sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    Some((start, -sweep))
}

/// Whether an angle in radians is a right angle (drawn as a square).
pub fn is_right(angle: f64) -> bool {
    (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    #[test]
    fn markers_are_light_fills_of_the_object_colour() {
        let c = geo_kernel::script::load("A = (0, 0)\nB = (1, 0)\nM = Midpoint(A, B)\n").unwrap();
        let a = c.id("A").unwrap();
        let m = c.id("M").unwrap();
        assert_eq!(color(&c, a), palette::FREE_POINT);
        assert_eq!(color(&c, m), palette::DEPENDENT_POINT);
        let (fill, ring) = marker(&c, a);
        assert!(fill.r > 180 && fill.b > 250, "{fill:?}");
        assert!(ring.r < fill.r);
        assert_eq!(over_white(Rgba::BLACK, 0.0), Rgba::WHITE);
    }

    #[test]
    fn sectors_run_from_the_first_arm_to_the_second() {
        // A right angle at the origin from the x axis to the y axis.
        let (start, sweep) = sector((1.0, 0.0), (0.0, 0.0), (0.0, 1.0)).unwrap();
        assert!(start.abs() < 1e-12);
        assert!((sweep + FRAC_PI_2).abs() < 1e-12);
        // The other way round is the reflex angle.
        let (start, sweep) = sector((0.0, 1.0), (0.0, 0.0), (1.0, 0.0)).unwrap();
        assert!((start - FRAC_PI_2).abs() < 1e-12 || (start + FRAC_PI_2).abs() < 1e-12);
        assert!((sweep + 1.5 * PI).abs() < 1e-12);
        assert!(sector((0.0, 0.0), (0.0, 0.0), (1.0, 0.0)).is_none());
        assert!(is_right(FRAC_PI_2) && !is_right(1.5));
    }

    #[test]
    fn angle_points_come_from_the_definition() {
        let c = geo_kernel::script::load(
            "A = (1, 0)\nB = (0, 0)\nC = (0, 1)\nα = Angle(A, B, C)\nd = Distance(A, C)\n",
        )
        .unwrap();
        let alpha = c.id("α").unwrap();
        assert_eq!(
            angle_points(&c, alpha),
            Some([(1.0, 0.0), (0.0, 0.0), (0.0, 1.0)])
        );
        assert_eq!(color(&c, alpha), palette::ANGLE);
        assert_eq!(angle_points(&c, c.id("d").unwrap()), None);
    }

    #[test]
    fn polygons_and_their_sides_are_brown_other_segments_are_not() {
        let c = geo_kernel::script::load(
            "A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)\nD = (5, 5)\ns = Segment(C, D)\n\
             n = 4\nr = Polygon(A, B, n)\nw = Segment(A, B)\n",
        )
        .unwrap();
        let brown: Vec<&str> = c
            .ids()
            .filter(|&id| color(&c, id) == palette::POLYGON)
            .map(|id| c.label(id))
            .collect();
        assert!(brown.contains(&"q") && brown.contains(&"r"), "{brown:?}");
        // The three sides of q and the four of r.
        assert_eq!(brown.len(), 2 + 3 + 4, "{brown:?}");
        assert_eq!(color(&c, c.id("s").unwrap()), palette::CURVE);
        // a segment made alone between two vertices keeps its own colour
        assert_eq!(color(&c, c.id("w").unwrap()), palette::CURVE);
    }
}
