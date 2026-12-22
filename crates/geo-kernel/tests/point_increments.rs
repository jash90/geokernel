use geo_kernel::expr::{point_increment_value, validate_point_increment, PointIncrement};
use geo_kernel::script::load;

#[test]
fn saved_numeric_list_steps_read_their_list_and_fit_the_style_budget() {
    let c = load("L = {2, 4, 8}\nn = 2").unwrap();
    // Vertical increments read by the reference XML loader, including the
    // canonical spellings written back by XMLBuilder.
    for (source, expected) in [
        ("Sum[L, n]", 6.0),
        ("Product[L, n]", 8.0),
        ("Product[L]", 64.0),
        ("Mean[L]", 4.666666666666667),
        ("Median[L]", 4.0),
        ("Min[L]", 2.0),
        ("Max[L]", 8.0),
        ("SD[L]", 2.494438257849293),
        ("stdevp[L]", 2.494438257849293),
        ("SampleSD[L]", 3.0550504633038935),
        ("stdev[L]", 3.0550504633038935),
        ("Variance[L]", 6.222222222222218),
        ("SampleVariance[L]", 9.333333333333336),
        ("If[Length[L] > 2, mean[L], 1]", 4.666666666666667),
        ("If[n < 2, Length[L], Sum[L, n]]", 6.0),
    ] {
        let Some(PointIncrement::ListExpression(ids)) =
            validate_point_increment(&c, source, 2048).unwrap()
        else {
            panic!("missing list step {source}");
        };
        assert_eq!(ids, [c.id("L").unwrap()], "{source}");
        let actual = point_increment_value(&c, source).unwrap();
        assert!((actual - expected).abs() < 1e-9, "{source} = {actual}");
    }
}

#[test]
fn list_steps_check_all_branches_and_limit_work() {
    let c = load("L = Sequence(1, 256)\nn = 2").unwrap();
    for source in [
        "If[true, Length[L], SetValue(n, 7)]",
        "If[L == L, Length[L], n]",
        "Sum[L, {false, true}]",
        "Product[L, {false, true}]",
    ] {
        assert!(
            validate_point_increment(&c, source, 2048)
                .unwrap()
                .is_none(),
            "{source}"
        );
        assert_eq!(point_increment_value(&c, source), None);
    }
    assert!(validate_point_increment(&c, "Mean[L]", 128).is_err());
    assert_eq!(
        point_increment_value(&c, "Mean[Sequence(1, 1000000)]"),
        None
    );
    assert_eq!(c.arithmetic_value("n"), Some(2.0));
}

#[test]
fn frequency_steps_match_saved_reference_values() {
    let c = load("n = 2\nL = {2,4,8}\nF = {1,n,1}\nG = {1,3}\nf(x) = 2*x+1").unwrap();
    // Linux XML reload of incrementY with two lists, including the
    // canonical spellings emitted by the reference writer.
    for (source, expected) in [
        ("mean[L, F]", 4.5),
        ("stdevp[L, F]", 2.179449471770337),
        ("stdev[L, F]", 2.516611478423583),
        ("Variance[L, F]", 4.75),
        ("SampleVariance[L, F]", 6.333333333333333),
        ("Product[L, F]", 256.0),
        ("Sum[L, F]", 18.0),
        ("Median[L, F]", 4.0),
        ("Q1[L, F]", 3.0),
        ("Q3[L, F]", 6.0),
        ("mad[L, F]", 1.75),
        ("SigmaXX[L, F]", 100.0),
        ("Mean[L, G]", 5.25),
        ("Sum[L, L]", 84.0),
        ("Product[L, L]", 17179869184.0),
        ("f(mean[L, F])", 10.0),
        ("Mean[{f(n), 3}, {1, 1}]", 4.0),
        ("Min[L, F]", 2.0),
        ("Max[L, F]", 8.0),
    ] {
        let Some(PointIncrement::ListExpression(ids)) =
            validate_point_increment(&c, source, 2048).unwrap()
        else {
            panic!("missing {source}")
        };
        for label in ["L", "F", "G"] {
            if source.contains(&format!("[{label},")) || source.contains(&format!(", {label}]")) {
                assert!(ids.contains(&c.id(label).unwrap()), "{source}: {label}");
            }
        }
        let actual = point_increment_value(&c, source).unwrap();
        assert!((actual - expected).abs() < 1e-9, "{source} = {actual}");
    }
}

#[test]
fn scalar_steps_use_the_numeric_expression_dispatch() {
    let c = load("f(x)=x^2\nn=2").unwrap();
    let source = "If[n > 1, f(n), 1]";
    assert!(matches!(
        validate_point_increment(&c, source, 2048).unwrap(),
        Some(PointIncrement::Scalar)
    ));
    assert_eq!(point_increment_value(&c, source), Some(4.0));
}
