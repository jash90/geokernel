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
        "Sum[L, L]",
        "Product[L, L]",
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
