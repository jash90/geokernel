//! Where a vector and a drop-down list start: the `<startPoint>` the
//! properties window or the file gave them (`Locateable.getStartPoint`).
//! No drawing calls.

use geo_kernel::kernel::{Construction, Id};

/// The `<startPoint>` of `id` in homogeneous coordinates: the point it
/// names or evaluates (`exp`, `label`), else its `x y z`. `Some(None)` names an
/// undefined point; `None` is no tag, or a point that is gone
/// (`removeStartPoint`). It reads the tags the
/// load journaled and the edits, as the hit test can.
pub(crate) fn tag(c: &Construction, id: Id) -> Option<Option<[f64; 3]>> {
    let tags = crate::properties::file_tags(c, None, id);
    let attr = |key: &str| tags.attr("startPoint", key);
    c.resolve_object_start_point(id, attr)
}

/// Where the vector `id` is drawn from when it was given a start point
/// (`DrawVector.updateStartPoint`): that point, the origin for a point at
/// infinity, and nothing for an undefined one. `None` leaves the start to
/// the kernel (`vector::start`). A start point that a press made is not
/// drawn before the next update (`Construction::set_vector_start`).
pub fn vector(c: &Construction, id: Id) -> Option<Option<(f64, f64)>> {
    if c.start_is_undrawn(id) {
        return Some(Some((0.0, 0.0)));
    }
    c.vector_anchor(id)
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
    use geo_kernel::Value;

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
    #[test]
    fn expression_anchors_follow_their_inputs_after_edits_and_reopening() {
        use crate::properties::Field::StartPoint;
        use crate::workbench::Workbench;

        let mut wb =
            Workbench::from_script("A = (1, 2)\nB = (5, 4)\nv = (2, 1)\nL = {1, 2}\na = 4")
                .unwrap();
        let initial_count = wb.construction().len();
        let starts = |wb: &Workbench| {
            let c = wb.construction();
            assert_eq!(c.len(), initial_count);
            (
                vector(c, c.id("v").unwrap()),
                drop_down(c, c.id("L").unwrap()),
            )
        };
        let labels = ["v".to_owned(), "L".to_owned()];
        let depth = wb.undo_depth();
        for bad in ["missing", "v", "2a", "Execute({})"] {
            assert!(wb.edit_property(&labels, StartPoint, bad, None).is_err());
        }
        assert_eq!(wb.undo_depth(), depth);
        wb.edit_property(&labels, StartPoint, "Midpoint[A, B]", None)
            .unwrap();
        assert_eq!(starts(&wb), (Some(Some((3.0, 3.0))), Some((3.0, 3.0))));
        assert!(wb.undo());
        assert_eq!(starts(&wb), (None, None));
        assert!(wb.redo());
        wb.edit_property(&labels[1..], StartPoint, "(x(A) + 1.5, sqrt(a))", None)
            .unwrap();
        assert_eq!(starts(&wb), (Some(Some((3.0, 3.0))), Some((2.0, 2.0))));

        wb.edit_property(
            &labels[..1],
            crate::properties::Field::VectorArrow,
            "1",
            None,
        )
        .unwrap();
        let mut native = Workbench::default();
        assert!(native.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        let reload = |doc: &Workbench| {
            let mut other = Workbench::default();
            other
                .load_bytes(&doc.export_ggb(None).unwrap(), "attachments")
                .unwrap();
            other
        };
        let archive = reload(&wb);
        let mut from_archive = Workbench::default();
        assert!(from_archive
            .restore_text(&archive.snapshot_text())
            .unwrap()
            .is_empty());
        for mut doc in [wb, native, archive, reload(&from_archive)] {
            let list = doc.construction().id("L").unwrap();
            assert_eq!(doc.file_tag(list, "startPoint", "absolute"), Some("true"));
            let point = doc.construction().id("A").unwrap();
            assert!(doc.move_point(point, 2.0, -1.0));
            assert_eq!(starts(&doc), (Some(Some((3.5, 1.5))), Some((3.0, 2.0))));
            let view = geo_kernel::svg::View {
                xmin: 0.,
                xmax: 10.,
                ymin: 0.,
                ymax: 10.,
            };
            let svg = geo_kernel::svg::render(doc.construction(), view, 500, 500);
            assert!(svg.contains(r#"<line x1="175.00" y1="425.00" x2="275.00" y2="375.00""#));
            assert!(svg.contains("<polyline points="));
            let a = doc.construction().id("a").unwrap();
            assert!(doc.set_number(a, -1.0));
            assert_eq!(starts(&doc).1, Some((0.0, 0.0)));
            assert!(doc.set_number(a, 9.0));
            assert_eq!(starts(&doc).1, Some((3.0, 3.0)));
        }
    }

    #[test]
    fn list_element_anchors_follow_the_index_through_an_archive() {
        use crate::properties::Field::StartPoint;
        use crate::workbench::Workbench;
        let mut wb = Workbench::from_script("L = {(1,2),(4,5)}\nn = 1\nv = (2,1)").unwrap();
        wb.edit_property(&["v".into()], StartPoint, "Element[L,n]", None)
            .unwrap();
        let mut restored = Workbench::default();
        restored
            .load_bytes(&wb.export_ggb(None).unwrap(), "anchor.ggb")
            .unwrap();
        for mut doc in [wb, restored] {
            let v = doc.construction().id("v").unwrap();
            let n = doc.construction().id("n").unwrap();
            assert_eq!(vector(doc.construction(), v), Some(Some((1.0, 2.0))));
            assert!(doc.set_number(n, 2.0));
            assert_eq!(vector(doc.construction(), v), Some(Some((4.0, 5.0))));
        }
    }

    #[test]
    fn named_line_and_conic_anchors_follow_their_inputs_after_reopening() {
        use crate::properties::Field::StartPoint;
        use crate::workbench::Workbench;

        let mut wb = Workbench::from_script(
            "A=(0,0)\nB=(4,0)\nC=(1,3)\ng=Line(A,B)\nq=Ellipse(A,B,C)\nv=(1,1)\nL={1,2}",
        )
        .unwrap();
        let size = wb.construction().len();
        wb.edit_property(&["v".into()], StartPoint, "ClosestPoint[g,(1,3)]", None)
            .unwrap();
        wb.edit_property(&["L".into()], StartPoint, "Center[q]", None)
            .unwrap();
        let mut archive = Workbench::default();
        archive
            .load_bytes(&wb.export_ggb(None).unwrap(), "anchor.ggb")
            .unwrap();
        let mut snapshot = Workbench::default();
        assert!(snapshot
            .restore_text(&wb.snapshot_text())
            .unwrap()
            .is_empty());
        for mut doc in [wb, archive, snapshot] {
            let check = |doc: &Workbench, foot, center| {
                let c = doc.construction();
                assert_eq!(c.len(), size);
                assert_eq!(vector(c, c.id("v").unwrap()), Some(Some(foot)));
                assert_eq!(drop_down(c, c.id("L").unwrap()), Some(center));
            };
            check(&doc, (1., 0.), (2., 0.));
            let b = doc.construction().id("B").unwrap();
            assert!(doc.move_point(b, 0., 4.));
            check(&doc, (0., 3.), (0., 2.));
            assert!(doc.undo());
            check(&doc, (1., 0.), (2., 0.));
        }
    }

    #[test]
    fn nested_anchor_commands_recompute_without_adding_construction_objects() {
        use crate::properties::Field::StartPoint;
        use crate::workbench::Workbench;

        let mut wb = Workbench::from_script("A = (0,0)\nn = 2\nv = (1,1)\nL = {1,2}").unwrap();
        let size = wb.construction().len();
        let labels = ["v".into(), "L".into()];
        wb.edit_property(
            &labels,
            StartPoint,
            "Translate[Midpoint[A,(n,2)],(3,1/3)]",
            None,
        )
        .unwrap();
        let mut archive = Workbench::default();
        archive
            .load_bytes(&wb.export_ggb(None).unwrap(), "anchor.ggb")
            .unwrap();
        let mut snapshot = Workbench::default();
        assert!(snapshot
            .restore_text(&wb.snapshot_text())
            .unwrap()
            .is_empty());
        for mut doc in [wb, archive, snapshot] {
            let check = |doc: &Workbench, x, y| {
                let c = doc.construction();
                assert_eq!(c.len(), size);
                assert_eq!(vector(c, c.id("v").unwrap()), Some(Some((x, y))));
                assert_eq!(
                    drop_down(c, c.id("L").unwrap()),
                    Some((x.trunc(), y.trunc()))
                );
            };
            check(&doc, 4., 1. + 1. / 3.);
            let a = doc.construction().id("A").unwrap();
            assert!(doc.move_point(a, 2., 4.));
            let n = doc.construction().id("n").unwrap();
            assert!(doc.set_number(n, 6.));
            check(&doc, 7., 3. + 1. / 3.);
        }
    }

    #[test]
    fn nested_anchor_auxiliaries_are_bounded_and_keep_undefined_inputs_live() {
        use geo_kernel::expr::{arithmetic_point_inputs, arithmetic_point_value};

        let mut c = load("A = (2,1)\nn = -1");
        let text = "Midpoint(A, (4,sqrt(n)))";
        let a = c.id("A").unwrap();
        let n = c.id("n").unwrap();
        assert_eq!(arithmetic_point_inputs(&c, text), Some(vec![a, n]));
        assert_eq!(arithmetic_point_value(&c, text), Some(Value::Undefined));
        geo_kernel::script::exec(&mut c, "n = 9").unwrap();
        assert_eq!(
            arithmetic_point_value(&c, text),
            Some(Value::Point { x: 3., y: 2. })
        );
        let cross = "Intersect(Line(A,(2,4)),Line((0,3),(5,3)))";
        assert_eq!(
            arithmetic_point_value(&c, cross),
            Some(Value::Point { x: 2., y: 3. })
        );
        let deep = format!("{}A{}", "Midpoint(A,".repeat(40), ")".repeat(40));
        for bad in [
            &deep[..],
            "Midpoint(A, SetValue(n,1))",
            "Vector(A,(n,2))",
            "Midpoint(A,missing)",
        ] {
            assert_eq!(arithmetic_point_inputs(&c, bad), None, "{bad}");
        }
        assert_eq!(c.value(n), Value::Number(9.));
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn a_saved_vector_uses_the_recorded_midpoint_expression() {
        let mut wb = crate::workbench::Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../golden/ggb/saved/saved-export-limits-002.xml"),
            "saved-export-limits-002",
        )
        .unwrap();
        let v = wb.construction().id("v").unwrap();
        assert_eq!(vector(wb.construction(), v), Some(Some((3.0, 3.0))));
        let a = wb.construction().id("A").unwrap();
        assert!(wb.move_point(a, 3.0, -2.0));
        assert_eq!(vector(wb.construction(), v), Some(Some((4.0, 1.0))));
    }
}
