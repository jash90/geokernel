//! The names a script line binds (`geo_kernel::bound`), as the journal uses
//! them.

pub(crate) use geo_kernel::bound::Bound;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::Workbench;

    fn free(line: &str) -> Vec<&str> {
        Bound::new(line).free_tokens().collect()
    }

    #[test]
    fn a_variable_of_a_function_names_no_object() {
        assert_eq!(free("f(t) = a t + t^2"), ["f", "a", "2"]);
        assert_eq!(free("n(n) := n + 1"), ["n", "1"]);
        assert_eq!(free("f( u , v ) = u v w"), ["f", "w"]);
        assert_eq!(free("f(2) = t"), ["f", "2", "t"]);
        assert_eq!(free("f(t) = t_{12} + {t, t_1}"), ["f", "t_{12}", "t_1"]);
        assert_eq!(free("a = f(t)"), ["a", "f", "t"]);
        assert_eq!(free("f(θ) = θ é # θ"), ["f", "é"]);
    }

    #[test]
    fn a_variable_of_a_command_is_bound_where_the_command_binds_it() {
        assert_eq!(
            free("l = Sequence(a k, k, k, 5)"),
            ["l", "Sequence", "a", "k", "5"]
        );
        assert_eq!(
            free("l = Sequence(k, 1, 5)"),
            ["l", "Sequence", "k", "1", "5"]
        );
        assert_eq!(free("l = Zip(k + m, k, {k}, m, L)"), ["l", "Zip", "k", "L"]);
        assert_eq!(
            free("l = IterationList(a + b, a, b, {a, 1}, n)"),
            ["l", "IterationList", "a", "1", "n"]
        );
        assert_eq!(
            free("c = Curve(Sum(i t, i, 1, t), t, t, 0, i)"),
            ["c", "Curve", "Sum", "1", "0", "i"]
        );
        assert_eq!(
            free("c = Curve(t, a t, t^2, t, 0, t)"),
            ["c", "Curve", "a", "2", "0", "t"]
        );
        assert_eq!(
            free("s = Surface(u, v, a u v, u, 0, v, v, u, 1)"),
            ["s", "Surface", "a", "0", "v", "u", "1"]
        );
        assert_eq!(
            free("s = Surface((u, v, a), u, 0, 1, v, 0, b)"),
            ["s", "Surface", "a", "0", "1", "0", "b"]
        );
        assert_eq!(
            free("s = Sequence(\"k)\" + k, k, 1, 2) + k"),
            ["s", "Sequence", "1", "2", "k"]
        );
    }

    #[test]
    fn a_number_and_a_power_are_no_part_of_a_name() {
        assert_eq!(
            free("n = 2a + a² + 1.5b_{12}"),
            ["n", "2", "a", "a", "1.5", "b_{12}"]
        );
        assert_eq!(
            free("n = 2E3 + 2E-3 + 2e3 + 2E"),
            ["n", "2E3", "2E-3", "2", "e3", "2", "E"]
        );
        assert_eq!(free("f(t) = 2t + 3a t²"), ["f", "2", "3", "a"]);
    }

    fn value(wb: &Workbench, label: &str) -> String {
        let c = wb.construction();
        crate::describe::object_text(c, c.id(label).unwrap())
    }

    fn workbench(script: &str) -> Workbench {
        Workbench::from_script(script).unwrap()
    }

    #[test]
    fn a_rename_leaves_the_variable_of_a_function_alone() {
        let mut wb = workbench("t = 5\nf(t) = t^2\na = f(t)\ntext = Text(f)\n");
        wb.set_scripts_allowed(true);
        wb.run_command("Rename(t, \"s\")").unwrap();
        assert!(
            wb.snapshot_text().contains("f(t) = t^2"),
            "{}",
            wb.snapshot_text()
        );
        assert!(
            wb.snapshot_text().contains("a = f(s)"),
            "{}",
            wb.snapshot_text()
        );
        wb.run_command("Rename(f, \"g\")").unwrap();
        assert!(
            wb.snapshot_text().contains("g(t) = t^2"),
            "{}",
            wb.snapshot_text()
        );
        assert!(wb.undo());
        assert!(wb.undo());
        assert!(
            wb.snapshot_text().contains("a = f(t)"),
            "{}",
            wb.snapshot_text()
        );
        let again = workbench(&wb.snapshot_text());
        assert_eq!(value(&again, "a"), value(&wb, "a"));
    }

    #[test]
    fn a_rename_reaches_a_name_beside_a_number_or_a_power() {
        let mut wb = workbench("e = 4\nn = 2e-3\nm = e² + 1\n");
        for (from, to) in [("e", "b"), ("b", "E3"), ("E3", "E"), ("E", "t")] {
            wb.rename(from, to).unwrap();
            for wb in [&wb, &workbench(&wb.snapshot_text())] {
                assert_eq!(value(wb, "n"), "5", "{to}");
                assert_eq!(value(wb, "m"), "17", "{to}");
            }
        }
    }

    /// A typed `1e-7` is a product, in the data of a stroke or a curve it is
    /// one number.
    #[test]
    fn a_rename_leaves_an_exponent_in_saved_data_alone() {
        let mut wb = Workbench::default();
        let curve = r#"<geogebra format="5.0"><construction>
            <element type="implicitpoly" label="c"><coefficients rep="array"
            data="[[-1.0,0.0,1e-7],[0.0,0.0,0.0],[1.0,0.0,0.0],[0.5,0.0,0.0]]"/></element>
            </construction></geogebra>"#;
        wb.load_bytes(curve.as_bytes(), "curve.xml").unwrap();
        for line in ["s = PenStroke((0, 0), (0.0000001, 1), (1, 1))", "e = 5"] {
            wb.run_line(line).unwrap();
        }
        let data = |wb: &Workbench| {
            let c = wb.construction();
            let (curve, stroke) = (c.id("c").unwrap(), c.id("s").unwrap());
            format!(
                "{:?} {:?}",
                c.implicit_coefficients(curve),
                c.stroke(stroke)
            )
        };
        let before = data(&wb);
        assert_eq!(before.matches("1e-7").count(), 2, "{before}");
        wb.rename("e", "k").unwrap();
        assert_eq!(data(&wb), before);
        assert_eq!(value(&wb, "k"), "5");
    }

    #[test]
    fn a_name_a_variable_would_hide_is_refused() {
        let mut wb = workbench("a = 2\nf(t) = a t\nl = Sequence(a k, k, 1, 3)\n");
        assert!(wb.rename("a", "t").is_err());
        assert!(wb.rename("a", "k").is_err());
        assert!(wb.construction().id("a").is_some());
        wb.rename("a", "b").unwrap();
        assert!(
            wb.snapshot_text().contains("f(t) = b t"),
            "{}",
            wb.snapshot_text()
        );
    }

    #[test]
    fn a_deletion_keeps_the_function_whose_variable_has_the_name() {
        let mut wb = workbench("t = 5\nf(t) = t^2\na = f(3)\nb = t + 1\n");
        let t = wb.construction().id("t").unwrap();
        assert!(wb.delete(t));
        assert_eq!(wb.construction().id("b"), None);
        assert_eq!(value(&wb, "a"), "9");
        let saved = wb.snapshot_text();
        assert!(saved.contains("f(t) = t^2"), "{saved}");
        assert!(wb.undo());
        assert_eq!(value(&wb, "b"), "6");
    }

    #[test]
    fn a_name_beyond_the_step_can_be_the_variable_of_a_command() {
        let mut wb = workbench("a = 2\nk = 5\n");
        assert!(wb.set_construction_step(0));
        wb.define("l = Sequence(k^2, k, 1, 3)").unwrap();
        wb.define("z1 = Zip(k + m, k, {1, 2}, m, {3, 4})").unwrap();
        wb.define("f(k) = k^2").unwrap();
        for line in [
            "r = Sequence(k^2, k, 1, k)",
            "r = Zip(k^2, k, {k, 2})",
            "r = KeepIf(k > 1, k, {k, 2})",
            "r = Sequence(k^2, k, 1, 3) + k",
            "f(x) = x + k",
            "r = {k, 2}",
        ] {
            assert!(wb.define(line).is_err(), "{line}");
        }
        assert_eq!(value(&wb, "l"), "{1, 4, 9}");
        assert_eq!(value(&wb, "z1"), "{4, 6}");
    }

    #[test]
    fn the_protocol_names_the_variables() {
        let mut wb = workbench("f(t) = t^2\nh(u,v) = u v\nd = Derivative(f)\n");
        wb.refresh_rows();
        let c = wb.construction();
        let seen: Vec<String> = ["f", "h", "d"]
            .iter()
            .map(|label| {
                let id = c.id(label).unwrap();
                let row = wb.current_rows().iter().find(|row| row.label == *label);
                crate::protocol::value(c, id, row)
            })
            .collect();
        assert_eq!(
            seen,
            ["f(t) = t^2", "h(u, v) = u v", "d(t) = Derivative(f)"]
        );
    }
}
