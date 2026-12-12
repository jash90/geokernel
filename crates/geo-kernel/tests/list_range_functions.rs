use geo_kernel::{kernel::text::ValueTemplate, script, Kind};

#[test]
fn matching_ranges_build_one_function_per_position() {
    let c = script::load("l1=(1..2)+x*(1..2)\nl2=x+y+(1..3)").unwrap();
    let first = c.elements(c.id("l1").unwrap()).unwrap();
    let second = c.elements(c.id("l2").unwrap()).unwrap();
    assert_eq!((first.len(), second.len()), (2, 3));
    for k in 0..first.len() {
        let id = first.function_at(k).unwrap();
        let n = k + 1;
        assert_eq!(
            c.template_value_string(id, ValueTemplate::Xml),
            Some(format!("{n} + (x * {n})"))
        );
        for x in [-8., -4., -2., -1., -0.5, 0., 0.5, 1., 2., 4., 8.] {
            assert_eq!(
                first.function_sample_at(&c, k, x),
                Some(n as f64 * (1. + x))
            );
        }
    }
    for k in 0..second.len() {
        let id = second.object_at(k).unwrap();
        let n = k + 1;
        assert_eq!(c.kind(id), Kind::FunctionNVar);
        assert_eq!(
            c.template_value_string(id, ValueTemplate::Xml),
            Some(format!("x + y + {n}"))
        );
        for x in [-8., -4., -2., -1., -0.5, 0., 0.5, 1., 2., 4., 8.] {
            let y = 1. - 2. * x;
            assert_eq!(c.function_value_xy(id, x, y), Some(x + y + n as f64));
        }
    }
}

#[test]
fn descending_ranges_keep_live_coefficients() {
    let mut c = script::load("a=2\nL=x*(a+(3..1))").unwrap();
    let id = c.id("L").unwrap();
    for a in [2., 5., -1.] {
        c.set_number(c.id("a").unwrap(), a).unwrap();
        let l = c.elements(id).unwrap();
        assert_eq!(l.len(), 3);
        for k in 0..3 {
            assert_eq!(
                l.function_sample_at(&c, k, 4.),
                Some(4. * (a + 3. - k as f64))
            );
        }
    }
}

#[test]
fn curve_lists_broadcast_scalar_coordinates_and_zip_ranges() {
    let mut c = geo_kernel::Construction::new();
    for (label, input, dx, scale, dy) in [
        ("l1", "f(r)=(r,sin(r)*(1..5))", false, false, false),
        ("l2", "f(r)=(r+(1..5),sin(r)*(1..5))", true, false, false),
        ("l3", "f(r)=((1..5)*r,sin(r)+1)", false, true, true),
    ] {
        let result = script::exec(&mut c, input).unwrap().unwrap();
        assert_eq!(c.label(result), label);
        assert!(c.id("f").is_none());
        let l = c.elements(result).unwrap();
        assert_eq!(l.len(), 5);
        for k in 0..5 {
            let n = k + 1;
            let id = l.object_at(k).unwrap();
            assert_eq!(c.curve_parameter(id), Some("r"));
            let x = if dx {
                format!("r + {n}")
            } else if scale {
                format!("({n} * r)")
            } else {
                "r".to_owned()
            };
            let y = if dy {
                "sin(r) + 1".to_owned()
            } else {
                format!("(sin(r) * {n})")
            };
            assert_eq!(
                c.template_value_string(id, ValueTemplate::Xml),
                Some(format!("({x}, {y})"))
            );
            let (x, y) = l.curve_sample_at(&c, k, 2.).unwrap();
            let n = n as f64;
            assert_eq!(
                x,
                if dx {
                    2. + n
                } else if scale {
                    2. * n
                } else {
                    2.
                }
            );
            let expected = if dy {
                2_f64.sin() + 1.
            } else {
                2_f64.sin() * n
            };
            assert!((y - expected).abs() < 1e-9);
        }
    }
}

#[test]
fn a_named_range_produces_linear_curves_even_at_zero() {
    let c = script::load("list1=(-2..2)\nL=(list1*t,(1-t)*(1-list1))").unwrap();
    let l = c.elements(c.id("L").unwrap()).unwrap();
    assert_eq!(l.len(), 5);
    for k in 0..5 {
        let v = k as f64 - 2.;
        assert_eq!(
            l.curve_sample_at(&c, k, 0.25),
            Some((v * 0.25, (1. - v) * 0.75))
        );
        let b = if v > 1. {
            "(-1)".to_owned()
        } else {
            (1. - v).to_string()
        };
        assert_eq!(
            c.template_value_string(l.object_at(k).unwrap(), ValueTemplate::Xml),
            Some(format!("(({v} * t), ((1 - t) * {b}))"))
        );
    }
}

#[test]
fn range_expansion_refuses_dynamic_or_excessive_lengths() {
    for rhs in [
        "x+(1..1000000)",
        "x+(1..n)",
        "x*(1..2)+(1..3)",
        "x+Sequence(n)",
    ] {
        assert!(script::load(&format!("n=2\nL={rhs}")).is_err(), "{rhs}");
    }
}

#[test]
fn automatic_curve_list_labels_fill_the_first_gap_and_skip_existing_objects() {
    let mut c = script::load("l1=4\nl3=(1,2)").unwrap();
    let first = script::exec(&mut c, "p(u)=(u,(1..2)*u)").unwrap().unwrap();
    assert_eq!(c.label(first), "l2");
    let next = script::exec(&mut c, "p(u)=(u,(1..2)*u)").unwrap().unwrap();
    assert_eq!(c.label(next), "l4");
    assert!(c.id("p").is_none());
    assert_eq!(c.kind(c.id("l1").unwrap()), Kind::Number);
    assert_eq!(c.kind(c.id("l3").unwrap()), Kind::Vector);
}
