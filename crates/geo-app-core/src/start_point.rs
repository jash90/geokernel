//! Where a vector and a drop-down list start: the `<startPoint>` the
//! properties window or the file gave them (`Locateable.getStartPoint`).
//! No drawing calls.

use geo_kernel::kernel::{Construction, Id, Kind, Value};

/// The `<startPoint>` of `id` in homogeneous coordinates: the point it
/// names (`exp`, `label`), else its `x y z`. `Some(None)` names an
/// undefined point; `None` is no tag, or a point that is gone
/// (`removeStartPoint`). It reads the tags the
/// load journaled and the edits, as the hit test can.
fn tag(c: &Construction, id: Id) -> Option<Option<[f64; 3]>> {
    let tags = crate::properties::file_tags(c, None, id);
    let attr = |key| tags.attr("startPoint", key);
    if let Some(name) = attr("exp").or_else(|| attr("label")) {
        return Some(match c.value(c.id(name)?) {
            Value::Point { x, y } => Some([x, y, 1.0]),
            _ => None,
        });
    }
    let number = |key| attr(key).and_then(|v| v.trim().parse::<f64>().ok());
    let [x, y] = [number("x"), number("y")];
    if x.is_none() && y.is_none() {
        return None;
    }
    Some(Some([
        x.unwrap_or(f64::NAN),
        y.unwrap_or(f64::NAN),
        number("z").unwrap_or(1.0),
    ]))
}

/// Where the vector `id` is drawn from when it was given a start point
/// (`DrawVector.updateStartPoint`): that point, the origin for a point at
/// infinity, and nothing for an undefined one. `None` leaves the start to
/// the kernel (`vector::start`).
pub fn vector(c: &Construction, id: Id) -> Option<Option<(f64, f64)>> {
    if c.kind(id) != Kind::Vector {
        return None;
    }
    Some(tag(c, id)?.and_then(|[x, y, z]| {
        let start = if z == 0.0 { (0.0, 0.0) } else { (x / z, y / z) };
        (start.0.is_finite() && start.1.is_finite()).then_some(start)
    }))
}

/// The place of the drop-down list `id` in canvas pixels when it has a
/// start point (`GeoList.getAbsoluteScreenLocX`): the coordinates of the
/// point cast to whole pixels, as the reference does with any point.
pub fn drop_down(c: &Construction, id: Id) -> Option<(f64, f64)> {
    let [x, y, z] = tag(c, id)?.unwrap_or([f64::NAN; 3]);
    // `(int)` of a double: toward zero, NaN to 0, saturated
    let pixel = |v: f64| f64::from(v as i32);
    Some((pixel(x / z), pixel(y / z)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(script: &str) -> Construction {
        geo_kernel::script::load(script).unwrap()
    }

    fn with_tag(c: &mut Construction, label: &str, attributes: &[(&str, &str)]) -> Id {
        let id = c.id(label).unwrap();
        let mut style = c.appearance(id).clone();
        style.file_tags.insert(
            "startPoint".to_owned(),
            attributes
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
        );
        c.set_appearance(id, style).unwrap();
        id
    }

    #[test]
    fn a_vector_starts_at_the_point_or_the_coordinates_it_was_given() {
        let mut c = load("A = (1, 2)\nv = (3, 1)\nu = (1, 1)\nw = (2, 2)\nU = (0/0, 1)");
        let v = with_tag(&mut c, "v", &[("exp", "A")]);
        assert_eq!(vector(&c, v), Some(Some((1.0, 2.0))));
        let u = with_tag(&mut c, "u", &[("x", "4"), ("y", "-2"), ("z", "2")]);
        assert_eq!(vector(&c, u), Some(Some((2.0, -1.0))));
        // at infinity from the origin, undefined not at all
        with_tag(&mut c, "u", &[("x", "1"), ("y", "0"), ("z", "0")]);
        assert_eq!(vector(&c, u), Some(Some((0.0, 0.0))));
        let w = with_tag(&mut c, "w", &[("exp", "U")]);
        assert_eq!(vector(&c, w), Some(None));
        // without the tag the kernel decides
        let a = c.id("A").unwrap();
        assert_eq!(vector(&c, a), None);
    }

    #[test]
    fn a_drop_down_takes_the_whole_pixels_of_its_start_point() {
        let mut c = load("A = (12.7, -3.9)\nL = {1, 2}\nM = {3}");
        let l = with_tag(&mut c, "L", &[("exp", "A"), ("absolute", "true")]);
        assert_eq!(drop_down(&c, l), Some((12.0, -3.0)));
        let m = c.id("M").unwrap();
        assert_eq!(drop_down(&c, m), None);
    }
}
