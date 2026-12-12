use geo_kernel::script;

#[test]
fn parametric_solve_ode_keeps_undefined_samples_after_stage_overflow() {
    // CommandsTest.cmdSolveODE, step 4234: this is a defined locus even
    // though its second step overflows before the final RK4 stage.
    let c = script::load("s = SolveODE[sin(x)(x), x^2(y), 42, 4, 13, 0.5]").unwrap();
    let locus = c.locus(c.id("s").unwrap()).unwrap();
    assert!(locus.defined);
    let points = &locus.points;
    assert_eq!(points.len(), 27);
    assert_eq!(
        (points[0].x, points[0].y, points[0].line_to),
        (42.0, 4.0, false)
    );
    assert!((points[1].x / -6.363954223556185e35 - 1.0).abs() < 1e-9);
    assert!((points[1].y / 1.4098717487190338e14 - 1.0).abs() < 1e-9);
    assert!(points[1..].iter().all(|p| p.line_to));
    assert!(points[2..].iter().all(|p| p.x.is_nan() && p.y.is_nan()));
}
