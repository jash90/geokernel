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
        "If[true, Length[L], Delete(L)]",
    ] {
        assert!(
            validate_point_increment(&c, source, 2048)
                .unwrap()
                .is_none(),
            "{source}"
        );
        assert_eq!(point_increment_value(&c, source), None);
    }
    for source in ["Sum[L, {false, true}]", "Product[L, {false, true}]"] {
        assert!(
            matches!(validate_point_increment(&c, source, 2048), Ok(Some(PointIncrement::ListExpression(ref ids))) if *ids == [c.id("L").unwrap()]),
            "{source}"
        );
        assert!(
            point_increment_value(&c, source).unwrap().is_nan(),
            "{source}"
        );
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

#[test]
fn xml_list_steps_follow_edits_to_inputs_and_function_bodies() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Length[L]", [3.0, 3.0, 3.0]),
        ("Sum[L]", [12.0, 11.0, 13.0]),
        ("Mean[L]", [4.0, 3.6666666666666665, 4.333333333333333]),
        ("Length[f(L)]", [3.0, 3.0, 3.0]),
        ("Sum[f(L)]", [78.0, 72.0, 86.0]),
        ("Mean[f(L)]", [26.0, 24.0, 28.666666666666668]),
        ("Sum[f({n,2})]", [12.0, 7.0, 19.0]),
        ("Sum[f(Reverse[L])]", [78.0, 72.0, 86.0]),
        (
            "Sum[sin(L)]",
            [2.8079531002747453, 2.74012665825696, 2.0397756815089307],
        ),
        ("Sum[L+K]", [21.0, 20.0, 22.0]),
        ("Sum[L*n]", [24.0, 11.0, 39.0]),
        ("Mean[L+1]", [5.0, 4.666666666666667, 5.333333333333333]),
        ("Sum[Reverse[L]]", [12.0, 11.0, 13.0]),
        ("Sum[Sort[L]]", [12.0, 11.0, 13.0]),
        ("Sum[Take[L,n]]", [10.0, 11.0, 8.0]),
        ("Sum[Take[L,1,n]]", [4.0, 2.0, 13.0]),
        ("Sum[First[L,n]]", [4.0, 2.0, 13.0]),
        ("Sum[Last[L,n]]", [10.0, 8.0, 13.0]),
        ("Sum[Join[L,K]]", [21.0, 20.0, 22.0]),
        ("Sum[Append[L,n]]", [14.0, 12.0, 16.0]),
        ("Length[Remove[L,K]]", [3.0, 2.0, 2.0]),
        ("Length[Unique[L]]", [2.0, 3.0, 3.0]),
        ("Sum[Flatten[{L,K}]]", [21.0, 20.0, 22.0]),
        ("Sum[Sequence[f(k),k,1,n]]", [9.0, 2.0, 23.0]),
        ("Sum[Zip[f(k),k,L]]", [78.0, 72.0, 86.0]),
        ("Sum[KeepIf[x>1,L]]", [12.0, 10.0, 13.0]),
        ("Product[Reverse[L],n]", [16.0, 8.0, 48.0]),
        ("Element[L,n]", [2.0, 2.0, 8.0]),
        ("L(n)", [2.0, 2.0, 8.0]),
        ("f(Element[L,n])", [6.0, 5.0, 67.0]),
        ("x(Element[S,n])", [3.0, 2.0, 5.0]),
        ("y(Element[S,n])", [4.0, 1.0, 6.0]),
        ("Length[Reverse[S]]", [3.0, 3.0, 3.0]),
        (
            "MeanX[S]",
            [3.3333333333333335, 3.3333333333333335, 3.3333333333333335],
        ),
        ("MeanY[S]", [4.0, 3.6666666666666665, 4.333333333333333]),
        ("Length[Element[T,n](L)]", [3.0, 3.0, 3.0]),
        ("Min[f(L)]", [6.0, 2.0, 7.0]),
        (
            "SD[f(L)]",
            [28.284271247461902, 29.017236257093817, 27.182510717166817],
        ),
        ("If[n>1,Sum[f(L)],Length[K]]", [78.0, 3.0, 86.0]),
        ("If[n>1,Sum[Reverse[L]],Min[K]]", [12.0, 1.0, 13.0]),
        ("Sum[If[n>1,L,K]]", [12.0, 9.0, 13.0]),
        ("Sum[Frequency[L]]", [3.0, 3.0, 3.0]),
        ("Sum[IterationList[g,1,n]]", [11.0, 4.0, 26.0]),
        ("Sum[k,k,1,n]", [3.0, 1.0, 6.0]),
        ("Sum[Element[L,k],k,1,n]", [4.0, 2.0, 13.0]),
        ("Product[Element[L,k],k,1,n]", [4.0, 2.0, 48.0]),
        ("Length[Take[L,n]]", [2.0, 3.0, 1.0]),
        ("Length[RemoveUndefined[L]]", [3.0, 3.0, 3.0]),
        ("Length[Union[L,K]]", [5.0, 5.0, 5.0]),
        ("Length[Intersection[L,K]]", [0.0, 1.0, 1.0]),
        ("Length[Zip[k^2,k,L]]", [3.0, 3.0, 3.0]),
        ("Length[KeepIf[x>1,L]]", [3.0, 2.0, 3.0]),
        ("Mean[KeepIf[k>1,k,L]]", [4.0, 5.0, 4.333333333333333]),
        ("CountIf[x>1,L]", [3.0, 2.0, 3.0]),
        ("CountIf[k>1,k,L]", [3.0, 2.0, 3.0]),
        ("Length[PointList[L]]", [0.0, 0.0, 0.0]),
        ("Length[PointList[M]]", [2.0, 2.0, 2.0]),
        ("Length[Unique[D]]", [2.0, 2.0, 2.0]),
        ("Length[Reverse[D]]", [3.0, 3.0, 3.0]),
        ("Sum[Frequency[D]]", [3.0, 3.0, 3.0]),
        ("Length[Frequency[D]]", [2.0, 2.0, 2.0]),
        ("Element[M,1,2]", [2.0, 1.0, 3.0]),
        ("M(1,2)", [2.0, 1.0, 3.0]),
        ("Sum[Element[M,1]]", [3.0, 2.0, 4.0]),
        ("Sum[Element[M,n]]", [8.0, 2.0, f64::NAN]),
        ("Sum[OrdinalRank[L]]", [6.0, 6.0, 6.0]),
        ("Sum[TiedRank[L]]", [6.0, 6.0, 6.0]),
        ("Sum[Union[L,K]]", [19.0, 19.0, 19.0]),
        ("Sum[Intersection[L,K]]", [0.0, 1.0, 3.0]),
        ("Sum[Remove[L,K]]", [12.0, 10.0, 10.0]),
        ("Product[Append[L,n]]", [64.0, 16.0, 144.0]),
        ("Sum[Insert[n,L,1]]", [14.0, 12.0, 16.0]),
        ("Sum[Insert[K,L,2]]", [21.0, 20.0, 22.0]),
        ("IndexOf[n,L]", [1.0, 2.0, 2.0]),
        ("IndexOf[n,L,2]", [2.0, 2.0, 2.0]),
        ("Sum[Classes[L,2]]", [15.0, 13.5, 15.0]),
        ("Percentile[L,0.5]", [2.0, 2.0, 3.0]),
        ("Percentile[L,W,0.5]", [5.0, 8.0, 3.0]),
        (
            "GeometricMean[L]",
            [3.1748021039363983, 2.519842099789746, 3.634241185664279],
        ),
        (
            "HarmonicMean[L]",
            [2.6666666666666665, 1.8461538461538463, 3.130434782608696],
        ),
        (
            "RootMeanSquare[L]",
            [4.898979485566356, 4.795831523312719, 5.066228051190222],
        ),
        ("GCD[L]", [2.0, 1.0, 1.0]),
        ("LCM[L]", [8.0, 8.0, 24.0]),
        ("Sxx[L]", [24.0, 28.666666666666664, 20.666666666666664]),
        ("Sxy[L,K]", [12.0, 12.0, 12.0]),
        ("Syy[S]", [8.0, 12.666666666666664, 4.666666666666664]),
        ("SigmaXY[S]", [46.0, 44.0, 48.0]),
        ("SigmaYY[S]", [56.0, 53.0, 61.0]),
        ("Covariance[L,K]", [4.0, 4.0, 4.0]),
        (
            "CorrelationCoefficient[L,K]",
            [0.8660254037844386, 0.7924058156930615, 0.9332565252573828],
        ),
        ("Spearman[L,K]", [0.8660254037844386, 0.5, 1.0]),
        ("Sum[Mode[L]]", [2.0, 0.0, 0.0]),
        ("Max[Mode[L]]", [2.0, f64::NAN, f64::NAN]),
        ("Sum[Sort[L,K]]", [12.0, 11.0, 13.0]),
        ("Length[If[b,L,K]]", [3.0, 3.0, 3.0]),
        ("If[Element[L,n]>1,Sum[L],Mean[K]]", [12.0, 11.0, 13.0]),
        ("If[b,Min[L],Max[K]]", [2.0, 5.0, 2.0]),
        (
            "If[IsDefined[Element[M,n,2]],Element[M,n,2],1]",
            [5.0, 1.0, 1.0],
        ),
        ("Element(Sort(L), 2)", [2.0, 2.0, 3.0]),
        ("Sum(Take(Sort(L), 1, 2))", [4.0, 3.0, 5.0]),
        ("Product(Last(Sort(L), 2))", [16.0, 16.0, 24.0]),
        ("Median(L)", [2.0, 2.0, 3.0]),
        (
            "SD(L)",
            [2.8284271247461903, 3.091206165165235, 2.624669291337271],
        ),
        ("Q3(L) - Q1(L)", [6.0, 7.0, 6.0]),
        (
            "Covariance(S)",
            [2.0, 2.4444444444444446, 1.5555555555555554],
        ),
        ("IndexOf(n, L)", [1.0, 2.0, 2.0]),
        ("Length(Unique(L))", [2.0, 3.0, 3.0]),
        ("CountIf(x > n, L)", [1.0, 2.0, 1.0]),
        ("Sum(KeepIf(x >= n, K))", [8.0, 9.0, 8.0]),
        ("Element(Frequency(D), Min(n, 2))", [1.0, 2.0, 1.0]),
        ("Determinant(M)", [-1.0, 2.0, -4.0]),
        ("Sum(Zip(f(a), a, K))", [41.0, 38.0, 44.0]),
        ("Min(Zip(g(a), a, L))", [5.0, 3.0, 5.0]),
        ("Determinant[M]", [-1.0, 2.0, -4.0]),
        ("Length[DivisorsList[n]]", [2.0, 1.0, 2.0]),
        ("Length[PrimeFactors[n]]", [1.0, 0.0, 1.0]),
        ("Sum[x(S)]", [10.0, 10.0, 10.0]),
        ("Sum[y(S)]", [12.0, 11.0, 13.0]),
        (
            "Mean[x(S)]",
            [3.3333333333333335, 3.3333333333333335, 3.3333333333333335],
        ),
        ("Mean[y(S)]", [4.0, 3.6666666666666665, 4.333333333333333]),
        ("Sum[If[b,f(L),g(K)]]", [78.0, 21.0, 86.0]),
        ("Length[T]", [2.0, 2.0, 2.0]),
        ("Sum[f(g(L))]", [345.0, 326.0, 372.0]),
        ("Sum[f(If[b,L,K])]", [78.0, 38.0, 86.0]),
        ("Sum[f(Sequence[k,k,1,n])]", [9.0, 2.0, 23.0]),
        ("Sum[First[f(L),n]]", [12.0, 5.0, 86.0]),
        ("Sum[Reverse[f(L)]]", [78.0, 72.0, 86.0]),
        ("Length[f(S)]", [3.0, 3.0, 3.0]),
        ("Sum[f(S)]", [44.0, 41.0, 47.0]),
        ("Sum[g(x(S))]", [23.0, 23.0, 23.0]),
        ("Length[f(M)]", [2.0, 2.0, 2.0]),
        ("Sum[f({})]", [0.0, 0.0, 0.0]),
        ("Sum[If[b,f(L),K]]", [78.0, 9.0, 86.0]),
        ("Sum[Zip[Sum[f({k,n})],k,L]]", [96.0, 78.0, 122.0]),
        ("Sum[f(L)]/Length[L]", [26.0, 24.0, 28.666666666666668]),
        ("If[b,Sum[f(L)],1]", [78.0, 1.0, 86.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn saved_steps_map_functions_over_rows_and_zip_locals() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Length[f(M)]", [2.0, 2.0, 2.0]),
        ("Sum[Flatten[f(M)]]", [47.0, 40.0, 56.0]),
        ("Element[f(M),2,1]", [11.0, 10.0, 12.0]),
        ("Length[Element[f(M),1]]", [2.0, 2.0, 2.0]),
        ("Sum[Element[f(M),1]]", [9.0, 4.0, 16.0]),
        ("Sum[Flatten[Zip[f(k),k,M]]]", [47.0, 40.0, 56.0]),
        ("Length[Element[T,n](L)]", [3.0, 3.0, 3.0]),
        ("Length[Element[T,n]*L]", [3.0, 3.0, 3.0]),
        ("Length[Element[T,n](M)]", [2.0, 2.0, 2.0]),
        ("Length[f*L]", [3.0, 3.0, 3.0]),
        ("Length[f L]", [3.0, 3.0, 3.0]),
        ("Length[Element[T,n]({2})]", [1.0, 1.0, 1.0]),
        ("If[IsDefined[Element[T,n](3)],1,2]", [1.0, 1.0, 2.0]),
        ("If[IsDefined[Element[T,n](L)],1,2]", [1.0, 1.0, 1.0]),
        (
            "If[IsDefined[Element[Element[T,n](L),1]],1,2]",
            [1.0, 1.0, 1.0],
        ),
        ("Length[Element[T,n+3](L)]", [3.0, 3.0, 3.0]),
        ("Sum[Zip[f(k),k,S]]", [44.0, 41.0, 47.0]),
        ("Length[f({true,false})]", [2.0, 2.0, 2.0]),
        ("Sum[f({true,false})]", [5.0, 3.0, 7.0]),
        ("Length[f({})]", [0.0, 0.0, 0.0]),
        ("Sum[Zip[Sum[f(k)],k,M]]", [47.0, 40.0, 56.0]),
        ("Sum[Zip[Sum[f({k,n})],k,L]]", [96.0, 78.0, 122.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn saved_steps_distinguish_function_application_from_function_products() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // These are the three live samples, before the next XML read.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("f(3)", [11.0, 10.0, 12.0]),
        ("Sum[f(L)]", [78.0, 72.0, 86.0]),
        ("Sum[Sequence[f(Element[L,k]),k,1,3]]", [78.0, 72.0, 86.0]),
        ("Length[Element[T,3](L)]", [3.0, 3.0, 3.0]),
        (
            "If[IsDefined[Element[Element[T,3](L),1]],1,2]",
            [1.0, 1.0, 1.0],
        ),
        ("If[IsDefined[Element[T,3](3)],1,2]", [2.0, 2.0, 2.0]),
        ("If[IsDefined[Element[T,0](3)],1,2]", [2.0, 2.0, 2.0]),
        ("Length[g*L]", [3.0, 3.0, 3.0]),
        ("Length[L*f]", [3.0, 3.0, 3.0]),
        ("Length[L*Element[T,n]]", [3.0, 3.0, 3.0]),
        ("Length[f+L]", [3.0, 3.0, 3.0]),
        ("Length[Element[T,n]+L]", [3.0, 3.0, 3.0]),
        ("Length[f*{}]", [0.0, 0.0, 0.0]),
        ("Length[f*{true,false}]", [2.0, 2.0, 2.0]),
        ("Length[f*{n}]", [1.0, 1.0, 1.0]),
        ("Length[f*T]", [2.0, 2.0, 2.0]),
        ("If[IsDefined[f*3],1,2]", [1.0, 1.0, 1.0]),
        ("If[IsDefined[Element[T,n]*n],1,2]", [1.0, 1.0, 2.0]),
        ("If[IsDefined[Element[T,n]*(0/0)],1,2]", [1.0, 1.0, 2.0]),
        ("If[IsDefined[Element[T,n]*L],1,2]", [1.0, 1.0, 1.0]),
        ("If[IsDefined[Element[f*L,4]],1,2]", [2.0, 2.0, 2.0]),
        ("If[IsDefined[Element[f*L,n]],1,2]", [1.0, 1.0, 1.0]),
        (
            "If[IsDefined[Element[Element[T,n]*L,4]],1,2]",
            [2.0, 2.0, 2.0],
        ),
        ("Length[f*(L+3)]", [3.0, 3.0, 3.0]),
        ("Length[Element[T,n]({})]", [0.0, 0.0, 0.0]),
        (
            "Sum[Zip[If[IsDefined[Element[T,k]*L],k,0],k,L]]",
            [12.0, 11.0, 13.0],
        ),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn named_functions_map_over_rows_booleans_and_points() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1\nZ = {{{1,2},{3,4}},{{5,6},{7,8}}}\nj(x) = x\nh(x) = x > n\nV = {-1, n, 3}\nr(x) = sqrt(x)").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Sum[Element[Element[Z,1],2]]", [7.0, 7.0, 7.0]),
        ("Sum[Element[j(Element[Z,1]),2]]", [7.0, 7.0, 7.0]),
        ("Sum[Element[f(Element[Z,n]),2]]", [117.0, 27.0, f64::NAN]),
        ("Sum[Flatten[f(Element[Z,1])]]", [38.0, 34.0, 42.0]),
        ("Sum[Flatten[f(Z)]]", [220.0, 212.0, 228.0]),
        ("Length[f(Z)]", [2.0, 2.0, 2.0]),
        ("Sum[Element[Element[f(Z),1],1]]", [9.0, 7.0, 11.0]),
        ("If[IsDefined[f(V)],1,2]", [1.0, 1.0, 1.0]),
        ("If[IsDefined[h(V)],1,2]", [1.0, 1.0, 1.0]),
        ("Length[h(V)]", [3.0, 3.0, 3.0]),
        ("CountIf[x>0,f(V)]", [3.0, 3.0, 3.0]),
        ("Sum[h(V)]", [1.0, 1.0, 0.0]),
        ("Length[r(V)]", [3.0, 3.0, 3.0]),
        ("If[IsDefined[Element[r(V),1]],1,2]", [2.0, 2.0, 2.0]),
        ("If[IsDefined[Element[h(V),1]],1,2]", [1.0, 1.0, 1.0]),
        ("Length[f({1,(2,3)})]", [2.0, 2.0, 2.0]),
        ("Sum[f({1,(2,3)})]", [9.0, 7.0, 11.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn mapping_an_erased_row_keeps_nested_rows() {
    let c = load("f(x) = x\nM = {{{1, 2}, {3, 4}}}").unwrap();
    let plain = point_increment_value(&c, "Sum[Element[Element[M, 1], 2]]");
    assert_eq!(plain, Some(7.0));
    assert_eq!(
        point_increment_value(&c, "Sum[Element[f(Element[M, 1]), 2]]"),
        plain
    );
}

#[test]
fn mapping_charges_the_body_for_each_element() {
    let body = vec!["sin(x)"; 64].join(" + ");
    let c = load(&format!("L = Sequence(1, 256)\ng(x) = x\nf(x) = {body}")).unwrap();
    let need = |source: &str| {
        [256, 1024, 4096, 16384, 65536, 262144]
            .into_iter()
            .find(|&n| matches!(validate_point_increment(&c, source, n), Ok(Some(_))))
            .unwrap_or(1048576)
    };
    assert_eq!(point_increment_value(&c, "Sum[g(L)]"), Some(32896.0));
    assert_eq!(point_increment_value(&c, "Sum[f(L)]"), None);
    assert!(need("Sum[f(L)]") >= 4 * need("Sum[g(L)]"));
}

#[test]
fn free_variable_is_not_a_mapped_step() {
    let c = load("L = Sequence(1, 3)\nf(x) = x^2").unwrap();
    assert!(matches!(
        validate_point_increment(&c, "Sum[f(L)] + x", 2048),
        Ok(Some(PointIncrement::ConstantNaN))
    ));
    assert_eq!(point_increment_value(&c, "Sum[f(L)]"), Some(14.0));
}

#[test]
fn boolean_lists_and_frequency_counts_in_steps() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1\nB = {true,false}\nC = {n>1,true,n<3}\nE = {}\nU = {true, n>1, true}\nq(x) = x>n").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Sum[B]", [1.0, 1.0, 1.0]),
        ("Sum(B)", [1.0, 1.0, 1.0]),
        ("Sum[U]", [3.0, 2.0, 3.0]),
        ("Sum[C]", [3.0, 2.0, 2.0]),
        ("Sum[{true,false}]", [1.0, 1.0, 1.0]),
        ("Sum[{true,n>1}]", [2.0, 1.0, 2.0]),
        ("Sum[Reverse[B]]", [1.0, 1.0, 1.0]),
        ("Sum[Sequence[k>n,k,1,3]]", [1.0, 2.0, 0.0]),
        ("Product[B]", [0.0, 0.0, 0.0]),
        ("Sum[L,B]", [2.0, 1.5, 2.5]),
        ("Sum[L,U]", [12.0, 10.0, 13.0]),
        ("Product[L,U]", [32.0, 16.0, 48.0]),
        ("Sum[q(L)]", [1.0, 2.0, 1.0]),
        ("Sum[Zip[k>n,k,L]]", [1.0, 2.0, 1.0]),
        ("Sum[First[C,2]]", [2.0, 1.0, 2.0]),
        ("Sum[B,n]", [1.0, 1.0, f64::NAN]),
        ("Sum[E]", [0.0, 0.0, 0.0]),
        ("Length[B]", [2.0, 2.0, 2.0]),
        ("Mean[B]", [0.5, 0.5, 0.5]),
        ("Sum[Element[{B,C},n]]", [3.0, 1.0, f64::NAN]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn brackets_select_the_command_before_a_numeric_label() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1\nB = {true,false}\nC = {n>1,true,n<3}\nE = {}\nU = {true, n>1, true}\nq(x) = x>n\nSum = 7").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Sum[B]", [1.0, 1.0, 1.0]),
        ("Sum[C]", [3.0, 2.0, 2.0]),
        ("Sum[E]", [0.0, 0.0, 0.0]),
        ("Sum[L]", [12.0, 11.0, 13.0]),
        ("Sum[L, 2]", [4.0, 3.0, 5.0]),
        ("Sum[q(L)]", [1.0, 2.0, 1.0]),
        ("Sum[Sequence[k>n,k,1,3]]", [1.0, 2.0, 0.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn anon_function_shapes_and_named_list_indexes() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // These are the three live samples, before the next XML read.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nU = {1,2}\nV = {1,2,3,4}\nE = {}\nt = 3").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Length[x*L]", [3.0, 3.0, 3.0]),
        ("Length[(x^2+n)*L]", [3.0, 3.0, 3.0]),
        ("Length[x^2+n*L]", [3.0, 3.0, 3.0]),
        ("Length[L+x^2+n]", [3.0, 3.0, 3.0]),
        ("Length[x^2+n/L]", [3.0, 3.0, 3.0]),
        ("Length[x^2+n^L]", [3.0, 3.0, 3.0]),
        ("Length[L^(x^2+n)]", [3.0, 3.0, 3.0]),
        ("If[IsDefined[x],n,1]", [2.0, 1.0, 3.0]),
        ("If[IsDefined[x^2+n],n,1]", [2.0, 1.0, 3.0]),
        ("If[IsDefined[f],n,1]", [2.0, 1.0, 3.0]),
        ("If[IsDefined[f*3],1,2]", [1.0, 1.0, 1.0]),
        ("If[Defined[x^2+n],n,1]", [2.0, 1.0, 3.0]),
        ("L(n)", [2.0, 2.0, 8.0]),
        ("L(n)+1", [3.0, 3.0, 9.0]),
        ("f(L(n))", [6.0, 5.0, 67.0]),
        ("Element[L,n]", [2.0, 2.0, 8.0]),
        ("Length[f*L]", [3.0, 3.0, 3.0]),
        ("Length[f*n*L]", [3.0, 3.0, 3.0]),
        ("Length[L*f*n]", [3.0, 3.0, 3.0]),
        ("Length[2*f*L]", [3.0, 3.0, 3.0]),
        ("Length[(f+n)+L]", [3.0, 3.0, 3.0]),
        ("Length[f*n*L+L]", [3.0, 3.0, 3.0]),
        ("Length[2*f(L)]", [3.0, 3.0, 3.0]),
        ("Length[(f+g)*L]", [3.0, 3.0, 3.0]),
        ("Length[If[n>1,f,g]*L]", [3.0, 3.0, 3.0]),
        ("Length[f*L+L]", [3.0, 3.0, 3.0]),
        ("Length[(f+x)*L]", [3.0, 3.0, 3.0]),
        ("Length[g*f*L]", [3.0, 3.0, 3.0]),
        ("If[IsDefined[f(L)],n,1]", [2.0, 1.0, 3.0]),
        ("Length[f*L+U]", [0.0, 0.0, 0.0]),
        ("Length[f*U+L]", [0.0, 0.0, 0.0]),
        ("Length[f*L+V]", [0.0, 0.0, 0.0]),
        ("Length[f*V+L]", [0.0, 0.0, 0.0]),
        ("Length[f*L+E]", [0.0, 0.0, 0.0]),
        ("Length[f*E+L]", [0.0, 0.0, 0.0]),
        ("Length[f*L+g*U]", [0.0, 0.0, 0.0]),
        ("Length[f*L+g*V]", [0.0, 0.0, 0.0]),
        ("Length[f*L+f*L]", [3.0, 3.0, 3.0]),
        ("Length[f*L+1]", [3.0, 3.0, 3.0]),
        ("Length[1+f*L]", [3.0, 3.0, 3.0]),
        ("Length[f*n*K]", [3.0, 3.0, 3.0]),
        ("Length[x*L+U]", [0.0, 0.0, 0.0]),
        ("Length[(x+L)*U]", [0.0, 0.0, 0.0]),
        ("Length[Sequence[1,n]*x]", [2.0, 1.0, 3.0]),
        ("Length[{x,x^2,n}]", [3.0, 3.0, 3.0]),
        ("Length[If[n>1,L,K]*x]", [3.0, 3.0, 3.0]),
        ("Length[t*L]", [3.0, 3.0, 3.0]),
        ("Length[y*L]", [3.0, 3.0, 3.0]),
        ("Length[z*L]", [3.0, 3.0, 3.0]),
        ("If[IsDefined[f*n*L],n,1]", [2.0, 1.0, 3.0]),
        ("Length[f*L*L]", [3.0, 3.0, 3.0]),
        ("Length[f*L/U]", [0.0, 0.0, 0.0]),
        ("Length[L^(g*U)]", [0.0, 0.0, 0.0]),
        ("Length[(f*n)^L]", [3.0, 3.0, 3.0]),
        ("Length[f*L+g]", [3.0, 3.0, 3.0]),
        ("Length[(f*L)*g]", [3.0, 3.0, 3.0]),
        ("Length[(f*L)*g*U]", [0.0, 0.0, 0.0]),
        ("Length[Zip[f*q,q,L]]", [3.0, 3.0, 3.0]),
        ("Length[Zip[f*k,k,L]]", [3.0, 3.0, 3.0]),
        ("If[IsDefined[Element[f*U+L,3]],n,1]", [1.0, 1.0, 1.0]),
        ("If[IsDefined[Element[f*U+L,2]],n,1]", [1.0, 1.0, 1.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn length_binds_only_its_own_formal_variable() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // These are the three live samples, before the next XML read.
    let mut c =
        load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1")
            .unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Length[t*L]", [3.0, 3.0, 3.0]),
        ("Length[y*L]", [3.0, 3.0, 3.0]),
        ("Length[z*L]", [3.0, 3.0, 3.0]),
        ("Length[f(x)*L]", [3.0, 3.0, 3.0]),
        ("Sum[Zip[f[k],k,L]]", [78.0, 72.0, 86.0]),
        ("Length[{x,x^2,n}] + n", [5.0, 4.0, 6.0]),
        ("If[IsDefined[t],n,1]", [2.0, 1.0, 3.0]),
        ("Length[f*(L+K)]", [3.0, 3.0, 3.0]),
        ("Length[2*(f*L)]", [3.0, 3.0, 3.0]),
        ("Length[sin(x)*L]", [3.0, 3.0, 3.0]),
        ("Length[f(x)^L]", [3.0, 3.0, 3.0]),
        ("Length[(x^2+n) * L]", [3.0, 3.0, 3.0]),
        ("Length[(f*n*L)^2]", [3.0, 3.0, 3.0]),
        ("Length[(f-L)*K]", [3.0, 3.0, 3.0]),
        ("Length[(f*L)/K]", [3.0, 3.0, 3.0]),
        ("Length[If[n>2,f*L,K]]", [3.0, 3.0, 3.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn explicit_command_brackets_do_not_invoke_named_functions_or_lists() {
    let c = load("n = 2\nL = {2,n,8}\nf(x) = x^2+n").unwrap();
    // The pinned Desktop reader drops these increments entirely. Zip
    // resolves f[k] in a different context, covered by the table above.
    for text in [
        "Length[f[L]]",
        "Sum[f[L]]",
        "f[n]",
        "L[n]",
        "If[IsDefined[f[x]],1,2]",
        "Length[w*L]",
        "Length[q*L]",
        "If[IsDefined[w],n,1]",
    ] {
        assert!(point_increment_value(&c, text).is_none(), "{text}");
    }
    // A free formal is distinct from an unknown command. The reader
    // writes a literal NaN in all four cases, never a live step.
    for text in [
        "Length[x*L]+x",
        "x+Length[x*L]",
        "Length[f(L)] + x",
        "Sum[f(x)*L]",
    ] {
        assert!(
            matches!(
                validate_point_increment(&c, text, 2048),
                Ok(Some(PointIncrement::ConstantNaN))
            ),
            "{text}"
        );
    }
}

#[test]
fn lengths_of_text_and_point_sums_and_local_range_steps() {
    let mut c = load("n = 2\nt = \"hi\"\nL = {2,n,8}\nS = {(1,2),(2,n),(5,7)}").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Length(t)", [2.; 3]),
        ("Length[t]", [2.; 3]),
        ("Length(t)+n", [4., 5., 3.]),
        ("Length[\"ab\"]", [2.; 3]),
        ("Length[\"😃\"]", [2.; 3]),
        ("Length[\"❗😃\"]", [3.; 3]),
        ("Sum(k,k,1,3)", [6.; 3]),
        ("Sum(k,k,1,n)", [3., 6., 1.]),
        ("Sum(k^2,k,1,n)", [5., 14., 1.]),
        ("Sum(1,2,3)", [6.; 3]),
        ("Product(k,k,1,n)", [2., 6., 1.]),
        ("Length(Text[n])", [1.; 3]),
        ("x(Sum(S)) / Length(S)", [8. / 3.; 3]),
        ("y(Sum(S)) / Length(S)", [11. / 3., 4., 10. / 3.]),
    ];
    let mut wrong = vec![];
    for (column, n) in [2., 3., 1.].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            if !accepted || !value.is_some_and(|v| (v - expected[column]).abs() <= 1e-9) {
                wrong.push(format!(
                    "n={n} {src}: expected {}, got {value:?}, accepted {accepted}",
                    expected[column]
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn point_steps_can_measure_the_current_fitted_line() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nS = {(1,2),(2,n),(5,7)}\nL = {1,n,4}\nA = (0,0)\nF = FitLine(S)\nB = (1,2)\nC = (2,n)\nD = (5,7)\ng: x = n").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        (
            "Slope(FitLine[S])",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Slope(FitLineX(S))",
            [1.4285714285714282, 1.6756756756756757, 1.2727272727272727],
        ),
        (
            "Slope(FitLineY(S))",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Slope(FitLine(Reverse(S)))",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Slope(FitLine(Take(S,1,n)))",
            [0.0, f64::NAN, 1.2692307692307692],
        ),
        (
            "Slope(FitLine(B,C,D))",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Slope(FitLine({B,C,D}))",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        ("Slope(Line(B,D))", [1.25, 1.25, 1.25]),
        (
            "2*Slope(FitLine(S))",
            [2.692307692307692, 2.8461538461538454, 2.5384615384615383],
        ),
        (
            "abs(Slope(FitLineX(S)))",
            [1.4285714285714282, 1.6756756756756757, 1.2727272727272727],
        ),
        (
            "n + Slope(FitLine(S)) - Slope(FitLineX(S))",
            [1.9175824175824177, 0.7474012474012468, 2.9965034965034967],
        ),
        ("x(Intersect(FitLine(S), g))", [2.0, 1.0, 3.0]),
        (
            "y(Intersect(FitLine(S),x=n))",
            [2.769230769230769, 0.9615384615384621, 4.423076923076923],
        ),
        (
            "y(Intersect(x=n,FitLine(S)))",
            [2.769230769230769, 0.9615384615384621, 4.423076923076923],
        ),
        (
            "x(Intersect(y=n,FitLine(S)))",
            [1.4285714285714286, 1.0270270270270268, 1.8787878787878787],
        ),
        (
            "x(Intersect(FitLineX(S),y=n))",
            [1.4999999999999998, 1.2741935483870965, 1.8809523809523807],
        ),
        (
            "x(Intersect(FitLine(S),Line(B,D)))",
            [7.00000000000001, 7.0000000000000115, 7.000000000000069],
        ),
        (
            "y(Intersect(FitLine(S), x=n+1))",
            [4.115384615384615, 2.384615384615385, 5.6923076923076925],
        ),
        (
            "x(Intersect(FitLine(S), y=x+n))",
            [5.555555555555556, 3.454545454545455, 8.857142857142861],
        ),
        (
            "x(Intersect(FitLine(S),xAxis))",
            [
                -0.05714285714285724,
                0.3243243243243238,
                -0.48484848484848536,
            ],
        ),
        (
            "y(Intersect(FitLine(S),yAxis))",
            [0.07692307692307705, -0.4615384615384607, 0.615384615384616],
        ),
        (
            "x(ClosestPoint(FitLine(S),A))",
            [
                -0.0368227248816413,
                0.21711491442542746,
                -0.2991501416430598,
            ],
        ),
        (
            "Distance(A,FitLine(S))",
            [0.04587107702596881, 0.2653594692521074, 0.3808444471406237],
        ),
        (
            "Distance(FitLine(S),A)",
            [0.04587107702596881, 0.2653594692521074, 0.3808444471406237],
        ),
        (
            "Slope(PerpendicularLine(A,FitLine(S)))",
            [-0.7428571428571429, -0.7027027027027029, -0.787878787878788],
        ),
        (
            "x(FitLine(S))",
            [11.666666666666668, 3.083333333333333, 1.375],
        ),
        (
            "y(FitLine(S))",
            [-8.666666666666668, -2.166666666666667, -1.0833333333333335],
        ),
        (
            "z(FitLine(S))",
            [0.6666666666666679, -0.9999999999999982, 0.6666666666666674],
        ),
        ("x(F)", [11.666666666666668, 3.083333333333333, 1.375]),
        (
            "y(F)",
            [-8.666666666666668, -2.166666666666667, -1.0833333333333335],
        ),
        (
            "z(F)",
            [0.6666666666666679, -0.9999999999999982, 0.6666666666666674],
        ),
        ("IsDefined(FitLine(S))", [1.0, 1.0, 1.0]),
        ("If(IsDefined(FitLine(S)),1,2)", [1.0, 1.0, 1.0]),
        ("Slope(FitLine(Sequence((k,k^2+n),k,1,3)))", [4.0, 4.0, 4.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn booleans_and_measurements_are_number_values_in_a_saved_step() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nS = {(1,2),(2,n),(5,7)}\nL = {1,n,4}\nA = (0,0)\nF = FitLine(S)\nB = (1,2)\nC = (2,n)\nD = (5,7)\ng: x = n\nb = n>1\nM = {true,false}").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("true", [1.0, 1.0, 1.0]),
        ("false", [0.0, 0.0, 0.0]),
        ("b", [1.0, 0.0, 1.0]),
        ("n>1", [1.0, 0.0, 1.0]),
        ("IsDefined(n)", [1.0, 1.0, 1.0]),
        ("IsDefined(S)", [1.0, 1.0, 1.0]),
        ("IsDefined(F)", [1.0, 1.0, 1.0]),
        ("Element(M,1)", [1.0, 1.0, 1.0]),
        ("n==2", [1.0, 0.0, 0.0]),
        ("If(n==1,true,false)", [0.0, 1.0, 0.0]),
        ("IsDefined(FitLine(Take(S,1,n)))", [1.0, 0.0, 1.0]),
        ("If(IsDefined(FitLine(Take(S,1,n))),n,8)", [2.0, 8.0, 3.0]),
        ("IsDefined(FitLine({A}))", [0.0, 0.0, 0.0]),
        ("If(IsDefined(FitLine(L)),1,2)", [2.0, 2.0, 2.0]),
        ("IsDefined(FitLine({B,B}))", [0.0, 0.0, 0.0]),
        ("30°", [std::f64::consts::FRAC_PI_6.next_up(); 3]),
        (
            "Angle(B,C,D)",
            [4.171969480114106, 5.034139534781332, 3.283489708193957],
        ),
        ("Slope(Line(B,C))", [-0.0, -1.0, 1.0]),
        ("Slope(Line(B,D))", [1.25, 1.25, 1.25]),
        (
            "Slope[FitLine[S]]",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        ("x[Intersect[FitLine[S],x=n]]", [2.0, 1.0, 3.0]),
        ("y[Intersect[FitLine[S], y=n]]", [2.0, 1.0, 3.0]),
        (
            "x[FitLine[S]]",
            [11.666666666666668, 3.083333333333333, 1.375],
        ),
        (
            "z[FitLine[S]]",
            [0.6666666666666679, -0.9999999999999982, 0.6666666666666674],
        ),
        (
            "Length(S)+Slope(FitLine(S))",
            [4.346153846153846, 4.4230769230769225, 4.269230769230769],
        ),
        (
            "Length(S)+Slope(F)",
            [4.346153846153846, 4.4230769230769225, 4.269230769230769],
        ),
        (
            "If(n>1,Slope(FitLine(S)),Sum(L))",
            [1.346153846153846, 6.0, 1.2692307692307692],
        ),
        (
            "Slope(FitLine(S))+x(A)",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Distance(Intersect(FitLine(S),x=n),A)",
            [3.415938970949926, 1.3872837536054954, 5.344493377997172],
        ),
        ("x(Intersect(x=n,y=n+1))", [2.0, 1.0, 3.0]),
        ("y(Intersect(Line(B,D),x=n))", [3.25, 2.0, 4.5]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn nested_geometry_in_a_step_is_read_only_and_shares_one_budget() {
    let c = load("n = 2\nS = Sequence((k,k^2+n), k, 1, 200)\nA = (0,0)").unwrap();
    let before = c.len();
    let expr = "Slope(FitLine(S))";
    assert!(!matches!(
        validate_point_increment(&c, expr, 30),
        Ok(Some(_))
    ));
    assert!(
        matches!(validate_point_increment(&c,expr,2048),Ok(Some(PointIncrement::ListExpression(ref ids))) if *ids==[c.id("S").unwrap()])
    );
    assert_eq!(point_increment_value(&c, expr), Some(201.0));
    let many = [expr; 20].join(" + ");
    assert_eq!(point_increment_value(&c, &many), None);
    for text in [
        "Slope(FitLine(Sequence((k,k),k,1,1000000)))",
        "Slope(FitLine(If(true,S,SetValue(n,5))))",
        "Slope(FitLine(If(true,S,Delete(A))))",
        "x(Intersect(x=n,y=SetValue(n,5)))",
    ] {
        assert!(point_increment_value(&c, text).is_none(), "{text}");
    }
    assert_eq!(c.len(), before);
    assert_eq!(c.value(c.id("n").unwrap()), geo_kernel::Value::Number(2.0));
}

#[test]
fn point_list_statistics_match_the_vertical_step_reader() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // These are the three live samples, before the next XML read.
    let mut c =
        load("n = 2\nS = {(1,2),(2,n),(5,7)}\nL = {1,n,4}\nA = (0,0)\nF = FitLine(S)").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        (
            "MeanX(S)",
            [2.6666666666666665, 2.6666666666666665, 2.6666666666666665],
        ),
        ("MeanY(S)", [3.6666666666666665, 3.3333333333333335, 4.0]),
        (
            "x(Sum(S)) / Length(S)",
            [2.6666666666666665, 2.6666666666666665, 2.6666666666666665],
        ),
        (
            "y(Sum(S)) / Length(S)",
            [3.6666666666666665, 3.3333333333333335, 4.0],
        ),
        ("Sum(L)", [7.0, 6.0, 8.0]),
        ("Sum(L, n)", [3.0, 1.0, 8.0]),
        ("SigmaXX(S)", [30.0, 30.0, 30.0]),
        ("SigmaXX(L)", [21.0, 18.0, 26.0]),
        (
            "Covariance(S)",
            [3.8888888888888893, 4.111111111111111, 3.666666666666668],
        ),
        (
            "Slope(FitLine(S))",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Slope(F)",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307692],
        ),
        (
            "Covariance(S) / (SigmaXX(S)/Length(S) - MeanX(S)^2)",
            [1.346153846153846, 1.4230769230769227, 1.2692307692307694],
        ),
        (
            "y(Intersect(FitLine(S), x=n))",
            [2.769230769230769, 0.9615384615384621, 4.423076923076923],
        ),
        (
            "RootMeanSquare(L)",
            [2.6457513110645907, 2.449489742783178, 2.943920288775949],
        ),
        (
            "RootMeanSquare(L)^2 - (Sum(L)/Length(L))^2",
            [1.5555555555555554, 1.9999999999999991, 1.5555555555555554],
        ),
        ("y(Element(Sort({(5,7),(2,n),(1,2)}), n))", [2.0, 2.0, 7.0]),
        ("x(Element(Sort(S),n))", [2.0, 1.0, 5.0]),
        ("SigmaXY(S)", [41.0, 39.0, 43.0]),
        ("SigmaYY(S)", [57.0, 54.0, 62.0]),
        (
            "Sxx(S)",
            [8.666666666666668, 8.666666666666668, 8.666666666666668],
        ),
        ("Sxy(S)", [11.666666666666668, 12.333333333333332, 11.0]),
        ("Syy(S)", [16.666666666666664, 20.666666666666664, 14.0]),
        (
            "CorrelationCoefficient(S)",
            [0.970725343394151, 0.921550640565428, 0.9986254289035241],
        ),
        (
            "PMCC(S)",
            [0.970725343394151, 0.921550640565428, 0.9986254289035241],
        ),
        (
            "SDX(S)",
            [1.699673171197595, 1.699673171197595, 1.699673171197595],
        ),
        (
            "SDY(S)",
            [2.357022603955158, 2.6246692913372702, 2.160246899469287],
        ),
        (
            "SampleSDX(S)",
            [2.081665999466133, 2.081665999466133, 2.081665999466133],
        ),
        (
            "SampleSDY(S)",
            [2.8867513459481287, 3.214550253664318, 2.6457513110645907],
        ),
        (
            "Mean(x(S))",
            [2.6666666666666665, 2.6666666666666665, 2.6666666666666665],
        ),
        ("Mean(y(S))", [3.6666666666666665, 3.3333333333333335, 4.0]),
        ("Sum(x(S))", [8.0, 8.0, 8.0]),
        ("Sum(y(S))", [11.0, 10.0, 12.0]),
        (
            "MeanX(Reverse(S))",
            [2.6666666666666665, 2.6666666666666665, 2.6666666666666665],
        ),
        ("MeanY(Take(S,1,n))", [2.0, 2.0, 4.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn step_measurements_read_coordinate_equations_and_recover_after_an_undefined_input() {
    use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // The fourth sample (a reload at n = 3) reproduced the third.
    let mut c = load("n = 2\nA = (0,0)\nB = (1,2)\nC = (2,1)\nk = n-1\nD = {(9,9),(8,7)}\nS = {A,B,C}\nT = Sequence((i,k*i^2),i,0,2)\nP = (n,k)\nU = {(0,0), (1,2), (2,2^n)}\nm = sqrt(n-2)\nv = (3,4)").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Distance(A,x=n)", [2.0, 1.0, 3.0]),
        ("Distance(A,y=n)", [2.0, 1.0, 3.0]),
        ("Distance(x=n,A)", [2.0, 1.0, 3.0]),
        (
            "Distance(A, y=x+n)",
            [SQRT_2, FRAC_1_SQRT_2, 2.1213203435596424],
        ),
        ("Slope(y=n*x+1)", [2.0, 1.0, 3.0]),
        ("Slope(y=x)", [1.0, 1.0, 1.0]),
        (
            "Distance(P,2x+y=n)",
            [1.3416407864998738, 0.447213595499958, 2.23606797749979],
        ),
        ("Distance(A,x=m)", [0.0, f64::NAN, 1.0]),
        ("y(Intersect(FitLine(S),x=m))", [0.5, f64::NAN, 1.0]),
        ("y(Intersect(FitLine(S),x=n+1))", [2.0, 1.5, 2.5]),
        ("y(Intersect(FitLineX(S),x=n+1))", [5.0, 3.0, 7.0]),
        (
            "y(Intersect(FitLine(T),x=n+1))",
            [5.666666666666667, 0.0, 15.333333333333334],
        ),
        (
            "y(Intersect(FitLine(Sequence((i,k*i^2),i,0,2)),x=n+1))",
            [5.666666666666667, 0.0, 15.333333333333334],
        ),
        (
            "y(Intersect(FitLine(U),x=n+1))",
            [6.0, 2.333333333333333, 15.333333333333334],
        ),
        ("z(P)", [0.0, 0.0, 0.0]),
        ("z(A)", [0.0, 0.0, 0.0]),
        ("z(v)", [0.0, 0.0, 0.0]),
        ("z(Intersect(FitLine(S),x=n))", [0.0, 0.0, 0.0]),
        ("z(Midpoint(B,C))", [0.0, 0.0, 0.0]),
        ("z(ClosestPoint(FitLine(S),A))", [0.0, 0.0, 0.0]),
        ("z(Line(B,C))", [-3.0, -3.0, -3.0]),
        ("x(Intersect(x=n,y=n+1))", [2.0, 1.0, 3.0]),
        ("y(Intersect(x=n,y=n+1))", [3.0, 2.0, 4.0]),
        ("z(Intersect(x=n,y=n+1))", [0.0, 0.0, 0.0]),
        ("x(ClosestPoint(y=x+n,A))", [-1.0, -0.5, -1.5]),
        ("y(ClosestPoint(y=x+n,A))", [1.0, 0.5, 1.5]),
        ("x(Midpoint(A,B))", [0.5, 0.5, 0.5]),
        ("y(Midpoint(A,B))", [1.0, 1.0, 1.0]),
        ("Distance((n,0), y=n)", [2.0, 1.0, 3.0]),
        ("IsDefined(x=n)", [1.0, 1.0, 1.0]),
        ("If(IsDefined(x=n),1,0)", [1.0, 1.0, 1.0]),
        ("Slope(Line(P, B))", [-1.0, f64::NAN, 0.0]),
        ("Slope(PerpendicularLine(A, x=n))", [-0.0, -0.0, -0.0]),
        ("Distance(A,y=sqrt(n-2)*x)", [0.0, f64::NAN, 0.0]),
        ("Distance(A,y=x^2)", [0.0, 0.0, 0.0]),
        ("z((2,n))", [0.0, 0.0, 0.0]),
        ("z(Sum(S))", [0.0, 0.0, 0.0]),
    ];
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for &(src, expected) in cases {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn point_steps_measure_anonymous_paths_and_fitted_lines() {
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // These are the three live samples, before the next XML read.
    let mut c = load("n = 2\nL = {2, n, 8}\nK = {1, 3, 5}\nA = (0, 0)\nf(x) = x^2 + n\ng(x) = 2 x + 1\nT = {f, g}\nS = {(2, n), (3, 4), (5, 6)}\nW = {1, n, 3}\nM = {{1, n}, {3, 5}}\nD = {\"a\", \"b\", \"a\"}\nb = n > 1\nh: x = n\nB = (1, n)\nq = Circle(B,2)").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Slope(FitLine(First(S,2)))", [2.0, 3.0, 1.0]),
        (
            "Distance(A,FitLine(First(S,2)))",
            [
                0.894427190999916,
                1.5811388300841898,
                std::f64::consts::FRAC_1_SQRT_2,
            ],
        ),
        ("x(Point(f))", [0.0, 0.0, 0.0]),
        ("y(Point(f))", [2.0, 1.0, 3.0]),
        ("x(Point(g))", [-0.4, -0.4, -0.4]),
        ("x(Intersect(f,g))", [1.0, 0.0, f64::NAN]),
        ("x(Intersect(f,g,1))", [1.0, 0.0, f64::NAN]),
        ("y(Intersect(f,g,2))", [f64::NAN, 5.0, f64::NAN]),
        ("x(Intersect(f,h))", [2.0, 1.0, 3.0]),
        ("y(Intersect(f,h))", [6.0, 2.0, 12.0]),
        (
            "x(Point(f,0.5))",
            [3.7000000000000006, 3.7000000000000006, 3.7000000000000006],
        ),
        (
            "y(Point(g,0.25))",
            [
                0.40000000000000124,
                0.40000000000000124,
                0.40000000000000124,
            ],
        ),
        (
            "y(Point(q,0.125))",
            [0.5857864376269049, -0.41421356237309515, 1.5857864376269049],
        ),
        ("x(Point(S))", [2.0, 2.0, 2.0]),
        ("x(Point(First(S,2)))", [2.0, 2.0, 2.0]),
        ("x(Point(First(L,2)))", [2.0, 2.0, 2.0]),
        ("y(Point(Last(L,2)))", [8.0, 8.0, 8.0]),
        (
            "x(Point(First(T,2)))",
            [
                -0.4000000000000008,
                -0.4000000000000008,
                -0.4000000000000008,
            ],
        ),
        ("x(Point(Sequence(i,i,1,2)))", [1.0, 1.0, 1.0]),
        (
            "x(Point(FitLine(S),0.25))",
            [2.4717948717948715, 1.295098039215688, 0.08333333333333326],
        ),
        (
            "y(Point(FitLine(S),0.75))",
            [
                -3.1076923076923086,
                -1.3696078431372563,
                -0.08333333333333326,
            ],
        ),
        ("Slope(Line(A,Point(f)))", [f64::NAN, f64::NAN, f64::NAN]),
        (
            "Distance(Point(g),B)",
            [2.280350850198276, 1.6124515496597098, 3.1304951684997055],
        ),
        (
            "x(ClosestPoint(f,B))",
            [0.5897545123014584, 0.5897545123014584, 0.5897545123014584],
        ),
        ("y(ClosestPoint(g,B))", [2.2, 1.4, 3.0]),
        (
            "Length(Vector(A,Point(f,0.5)))",
            [16.120362899140954, 15.14879863223484, 17.095206930599],
        ),
        ("x(Point(Segment(A,B),0.25))", [0.25, 0.25, 0.25]),
        ("x(Intersect(FitLine(S),h))", [2.0, 1.0, 3.0]),
        ("x(Point(h))", [2.0, 1.0, 3.0]),
        (
            "x(Point(f,1))",
            [11.700000000000001, 11.700000000000001, 11.700000000000001],
        ),
        ("y(Point(g,0))", [-7.6, -7.6, -7.6]),
        (
            "x(Point(f,2))",
            [11.700000000000001, 11.700000000000001, 11.700000000000001],
        ),
        (
            "y(Point(q,-0.25))",
            [1.9999999999999998, 0.9999999999999998, 2.9999999999999996],
        ),
        (
            "y(Intersect(h,q,2))-y(Intersect(h,q,1))",
            [-3.4641016151377544, -4.0, f64::NAN],
        ),
        ("y(Intersect(f,g,1))-y(A)", [3.0, 1.0, f64::NAN]),
        (
            "Distance(Intersect(f,g,1),Intersect(f,g,2))",
            [f64::NAN, 4.47213595499958, f64::NAN],
        ),
        ("x((y(Intersect(h,g))-y(B),0))", [3.0, 2.0, 4.0]),
        (
            "Distance(B,Point(q))",
            [1.9999999999999998, 1.9999999999999998, 1.9999999999999998],
        ),
        (
            "y(ClosestPoint(g,B))-y(B)",
            [0.20000000000000018, 0.3999999999999999, 0.0],
        ),
        (
            "Length(Segment(Intersect(h,g),Element(S,1)))",
            [3.0, 2.23606797749979, 4.123105625617661],
        ),
        ("y(Point(q,0.25))-y(Point(q,0.75))", [-4.0, -4.0, -4.0]),
        ("y(Point(Segment(A,B),0.5))-y(A)", [1.0, 0.5, 1.5]),
        ("Slope(Line(B,Intersect(h,f)))", [4.0, f64::NAN, 4.5]),
        (
            "Slope(Segment(Intersect(h,g),Element(S,1)))",
            [f64::NAN, -2.0, 4.0],
        ),
        (
            "y(Intersect(q,g,2))-y(Intersect(q,g,1))",
            [3.4871191548325386, 3.2, 3.577708763999663],
        ),
        (
            "Slope(FitLine(S))",
            [1.2857142857142865, 1.5714285714285727, 1.0],
        ),
        (
            "Slope(FitLineX(S))",
            [1.3333333333333333, 1.7272727272727264, 1.0],
        ),
        (
            "Slope(FitLine({Element(S,1),Element(S,3)}))",
            [1.3333333333333333, 1.6666666666666667, 1.0],
        ),
        ("Slope(FitLine(Last(S,2)))", [1.0, 1.0, 1.0]),
        (
            "y(Intersect(FitLine(S),h))",
            [2.2857142857142847, -3.8064789415719675e-15, 4.0],
        ),
        (
            "x(Intersect(FitLine(S),g))",
            [
                -1.800000000000005,
                -6.00000000000003,
                -3.3306690738754696e-16,
            ],
        ),
        (
            "x(Intersect(FitLine(S),FitLine(Last(S,2))))",
            [4.499999999999997, 4.499999999999999, f64::NAN],
        ),
        (
            "Distance(B,FitLine(S))",
            [0.6139406135149212, 0.5368754921931612, 0.7071067811865477],
        ),
        (
            "f(Slope(FitLine(S)))",
            [3.653061224489798, 3.469387755102045, 4.0],
        ),
        (
            "x(ClosestPoint(q,A))",
            [0.10557280900008414, -0.4142135623730949, 0.3675444679663239],
        ),
        (
            "x(ClosestPoint(FitLine(S),ClosestPoint(q,A)))",
            [0.2805787813462681, 0.4047593596528847, 0.23508893593264837],
        ),
        (
            "Slope(FitLine({ClosestPoint(q,A),Element(S,1)}))",
            [0.9442719099991588, 0.585786437626905, 1.1622776601683789],
        ),
        ("x(Point(q))", [0.10557280900008414; 3]),
    ];
    let mut owners = Vec::new();
    for (i, &(src, _)) in cases.iter().enumerate() {
        let id = c
            .add(
                &format!("P{}", i + 1),
                geo_kernel::Def::FreePoint { x: 0., y: 0. },
            )
            .unwrap();
        let mut style = c.appearance(id).clone();
        style
            .file_tags
            .insert("incrementY".into(), vec![("val".into(), src.into())]);
        c.set_appearance(id, style).unwrap();
        owners.push(id);
    }
    let mut failures = Vec::new();
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (&(src, expected), &id) in cases.iter().zip(&owners) {
            let accepted = matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)));
            let value = c.vertical_increment(id, src);
            let want = expected[column];
            if !accepted
                || !value.is_some_and(|v| (v - want).abs() <= 1e-9 || (v.is_nan() && want.is_nan()))
            {
                failures.push(format!(
                    "n={n} {src}: expected {want}, got {value:?}, accepted {accepted}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn increments_deferred_by_a_shared_budget_follow_the_actual_path_on_read() {
    use geo_kernel::expr::{with_evaluation_budget, work_done};
    // Desktop with incrementY on a free point. The x coordinate is 2,
    // then -1 with the same path parameter and 5 after the next edit.
    for src in [
        "x(Point(q))+Slope(FitLine(S))",
        "Slope(FitLine(S))+x(Point(q))",
    ] {
        let mut c =
            load("n = 2\nM = (3*(n - 1),3*(2 - n))\nq = Circle(M,1)\nS = Sequence((k,k^2),k,1,80)")
                .unwrap();
        let mut owners = Vec::new();
        for i in 1..=128 {
            let id = c
                .add(
                    &format!("P{i}"),
                    geo_kernel::Def::FreePoint { x: 0., y: 0. },
                )
                .unwrap();
            let mut style = c.appearance(id).clone();
            style
                .file_tags
                .insert("incrementY".into(), vec![("val".into(), src.into())]);
            c.set_appearance(id, style).unwrap();
            assert!(c.has_path_placement(id));
            owners.push(id);
        }
        let n = c.id("n").unwrap();
        let before = work_done();
        with_evaluation_budget(4096, || c.set_number(n, 1.)).unwrap();
        assert!(work_done() - before <= 4096);
        for id in &owners {
            assert_eq!(
                c.vertical_increment(*id, src),
                Some(80.),
                "{} {src}",
                c.label(*id)
            );
        }
        c.set_number(n, 3.).unwrap();
        for id in owners {
            assert_eq!(
                c.vertical_increment(id, src),
                Some(86.),
                "{} {src}",
                c.label(id)
            );
        }
    }
}

#[test]
fn the_copy_of_a_list_element_in_an_if_keeps_its_type_until_an_xml_read() {
    // At n = 2 a text is copied, even though If selects the first
    // branch. At n = 3 a fresh XML read copies a numeric element.
    let mut c = load("n = 2\nA = (0,0)\nB = (1,1)\nL = {n,\"a\",3}\nK = {1,2,3}").unwrap();
    let a = c.id("A").unwrap();
    let b = c.id("B").unwrap();
    let attach = |c: &mut geo_kernel::Construction, id, source: &str| {
        let mut style = c.appearance(id).clone();
        style
            .file_tags
            .insert("incrementY".into(), vec![("val".into(), source.into())]);
        c.set_appearance(id, style).unwrap();
    };
    let source = "If[n==2,0,Element[L,n]]+1";
    let n = c.id("n").unwrap();
    attach(&mut c, a, source);
    assert_eq!(c.vertical_increment(a, source), Some(1.));
    c.set_number(n, 1.).unwrap();
    assert!(c.vertical_increment(a, source).unwrap().is_nan());
    // The very same expression assigned to B now has a numeric branch.
    attach(&mut c, b, source);
    assert_eq!(c.vertical_increment(b, source), Some(2.));
    c.set_number(n, 3.).unwrap();
    assert!(c.vertical_increment(a, source).unwrap().is_nan());
    assert_eq!(c.vertical_increment(b, source), Some(4.));
    c.reload_anonymous_placements();
    assert_eq!(c.vertical_increment(a, source), Some(4.));
    assert_eq!(c.vertical_increment(b, source), Some(4.));
    c.set_number(n, 2.).unwrap();
    assert_eq!(c.vertical_increment(a, source), Some(1.));
    c.reload_anonymous_placements();
    c.set_number(n, 1.).unwrap();
    assert!(c.vertical_increment(a, source).unwrap().is_nan());
}

#[test]
fn a_formal_parameter_is_a_function_unless_its_command_consumes_it() {
    let c = load("n = 2\nL = {2,n,8}\nf(x) = x^2+n\nA = (0,0)").unwrap();
    for src in [
        "x",
        "y",
        "z",
        "t",
        "x+y",
        "x+z",
        "x*t",
        "x + n",
        "x - x + n",
        "x^2+sin(x)",
        "x(x)",
        "x(n+x)",
        "x(x+y)",
        "x(t*x)",
        "y(y)",
        "z(z)",
        "t(t)",
        "x(x^2)",
        "x(1)+x",
        "x+x(n)",
        "x(f(x))",
        "y(1)+y",
        "y(x)+y",
        "y(n+y)",
        "z(x)+z",
        "t(1)",
        "t(x)",
        "x(1)+sin(x)",
        "x(y)+x",
        "x(x(A))+x",
        "Length(L)+f",
        "If(n>1,L,x)",
        "f",
        "f(x)",
        "If(n>1,3,f)",
        "If(n>1,3,f(x))",
        "If(n>1,x,n)",
        "If(n>1,n,x)",
        "If(n>1,3,x^0)",
        "If(x>0,n,0)",
        "f(L)",
        "x*L",
        "L",
        "L+1",
        "{1,2}",
        "A",
        "(1,2)",
        r#""abc""#,
        "If(n>1,L,L)",
        "If(n>1,f,f)",
        "Sum(L+x)",
        "Sum(x^0*L)",
        "Sum(Sequence(x,k,1,3))",
        "If(n>1,3,Sum(x*L))",
        "If(n>1,3,Element(x*L,n))",
        "Element(x*L,1)",
        "Sum(If(n>1,x*L,L))",
        "x(Sum(x*L))",
        "Zip[f[k], k, L]",
    ] {
        assert!(
            matches!(
                validate_point_increment(&c, src, 2048),
                Ok(Some(PointIncrement::ConstantNaN))
            ),
            "{src}"
        );
    }
    for src in [
        "w",
        "y(x)",
        "x(y)",
        "x(z)",
        "x(t)",
        "x(1)",
        "y(n)",
        "x(n)",
        "x(x(A))",
        "x(y+1)",
        "x(n+y)",
        "x(f(n))",
        "x(f(L))",
        "x(Sum(L))",
        "x(Sum(If(n>1,L,x*L)))",
        "x(x(A))+y",
        "x(y)*y",
        "y(x)*x",
        "y(f(x))",
        "y(f)",
        "y(t)",
        "Sum(L,x)",
        "Sum(f(L),x)",
        "Sum(L,x+1)",
        "Sum(L,f)",
        "Sum(L,f(x))",
        "Sum(L,x^0)",
        "Sum(L,If(n>1,n,x))",
        "Mean(L,x)",
        "Element(L,x)",
        "Element(L,x+1)",
        "Sum(Sequence(k,k,1,x))",
        "Length(Sequence(k,k,1,x))",
        "Length(x)",
        "Sum(x)",
    ] {
        assert!(
            matches!(validate_point_increment(&c, src, 2048), Ok(None)),
            "{src}"
        );
    }
    let live = "Sum(If(n>1,L,x*L))";
    for budget in 0..200 {
        assert!(
            !matches!(
                validate_point_increment(&c, live, budget),
                Ok(Some(PointIncrement::ConstantNaN))
            ),
            "budget {budget}"
        );
    }
}

#[test]
fn defined_checks_the_initial_function_fold_and_its_live_row_count() {
    let mut c =
        load("n = 2\nL = {2,n,8}\nf(x) = x^2+n\nU = {x,x^2,n x}\nV = {1,0/0,3}\nF = {n,x^2,3}")
            .unwrap();
    // A selected function can have a pole without the function
    // itself being undefined. An empty fold or an excessive count
    // makes the function undefined.
    const NA: f64 = f64::NAN;
    for (i, n) in [2., 1., 3.].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (src, want) in [
            ("IsDefined(Sum(x*L))", [1.; 3]),
            ("IsDefined(Product(x*L))", [1.; 3]),
            ("IsDefined(Sum(x^0*L))", [1.; 3]),
            ("IsDefined(Product((x+1)*V))", [1.; 3]),
            ("IsDefined(Sum((x+1)*V))", [1.; 3]),
            ("IsDefined(Sum(x*L,0))", [0.; 3]),
            ("IsDefined(Sum(x*L,n+1))", [1., 1., 0.]),
            ("IsDefined(Sum(U,n+1))", [1., 1., 0.]),
            ("IsDefined(Sum(U,0))", [0.; 3]),
            ("IsDefined(Sum(U))", [1.; 3]),
            ("IsDefined(Product(U))", [1.; 3]),
            ("IsDefined(Sum(F))", [1.; 3]),
            ("IsDefined(Product(F))", [1.; 3]),
            ("IsDefined(x(f))", [1.; 3]),
            ("IsDefined(x(f)*L)", [1.; 3]),
            ("IsDefined(f*L)", [1.; 3]),
            ("IsDefined(f+n)", [1.; 3]),
            ("IsDefined(x(Sum(U)))", [1.; 3]),
            ("Sum(If(n>1,L,x*L))", [12., NA, 13.]),
            ("Sum(If(n>1,L,f(L)))", [12., 72., 13.]),
            ("Sum(L,Length(x*L))", [12., 11., 13.]),
            ("Sum(f(L))", [78., 72., 86.]),
        ] {
            let got = point_increment_value(&c, src);
            let want = want[i];
            assert!(
                got.is_some_and(|x| (x - want).abs() <= 1e-9 || (x.is_nan() && want.is_nan())),
                "{src} at {n}: expected {want} got {got:?}"
            );
        }
    }
}

#[test]
fn primed_step_functions_apply_without_adding_derivative_objects() {
    // Desktop XML evaluation at n=2,1,3. Includes the examples where
    // treating a prime as a multiplication gives a different result.
    let mut c = load("n = 2\nA = (n, 4)\nf(x) = n*x\ng(x) = x^3+n*x^2-1\nh(x) = sin(n*x)\np(x) = If(x < 2,x,n*x)\nq(x) = 1/(x - n)\nr(x) = 7\nK = {1,n,3}\nL = {(1,1),(2,1)}\nV = {true,false}\nW = {\"a\",\"b\"}\nU = {x,x^2}").unwrap();
    let len = c.len();
    let mut failures = Vec::new();
    for (stage, n) in [2., 1., 3.].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (src, want) in [
            ("f'(5)", [2., 1., 3.]),
            ("f'(5) + f(1)", [4., 2., 6.]),
            ("g'(1)", [7., 5., 9.]),
            ("g'(n)", [20., 5., 45.]),
            ("g'(1)^2", [49., 25., 81.]),
            ("g''(1)", [10., 8., 12.]),
            ("g'''(1)", [6.; 3]),
            ("g''''(n)", [0.; 3]),
            ("g''(n)", [16., 8., 24.]),
            ("g''(n)+f'(2)", [18., 9., 27.]),
            ("h'(0)", [2., 1., 3.]),
            ("-h''(pi/(2*n))", [4., 1., 9.]),
            (
                "h'(n)",
                [-1.3072872417272239, 0.5403023058681398, -2.7333907856540307],
            ),
            ("p'(n)", [2., 1., 3.]),
            ("q'(2)", [f64::NEG_INFINITY, -1., -1.]),
            ("g'(A)", [20., 5., 45.]),
            ("g'(y(A))", [64., 56., 72.]),
            ("g'((n,4))", [20., 5., 45.]),
            ("g'(1,n)", [7., 5., 9.]),
            ("g'(true)", [7., 5., 9.]),
            ("f’(5)", [2., 1., 3.]),
            ("g'(Element(K, 3))", [39., 33., 45.]),
            ("g'(Element(K,n))", [20., 5., 45.]),
            ("g'(f'(n))", [20., 5., 45.]),
            ("g'(f(n))", [64., 5., 297.]),
            ("f'(f'(f'(n)))", [2., 1., 3.]),
            ("g'(g'(1))", [175., 85., 297.]),
            ("Sum(g'(K))", [66., 43., 99.]),
            ("Length(g'(K))", [3.; 3]),
            ("Sum(g'(L))", [27., 21., 33.]),
            ("Sum(g'(V))", [7., 5., 9.]),
            ("Sum(r'(K))", [0.; 3]),
            ("Length(r'(K))", [3.; 3]),
            ("Sum(g'(Sequence(k,k,1,n)))", [27., 5., 78.]),
            ("Sum(Sequence(g'(k),k,1,n))", [27., 5., 78.]),
            ("Sum(Zip(g'(k),k,K))", [66., 43., 99.]),
            ("If(n>1,g'(2),2)", [20., 2., 24.]),
            ("IsDefined(f')", [1.; 3]),
            ("IsDefined(g'(n))", [1.; 3]),
        ] {
            let got = point_increment_value(&c, src);
            let want = want[stage];
            if !matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)))
                || !got.is_some_and(|x| x == want || (x - want).abs() <= 1e-9)
            {
                failures.push(format!("n={n} {src}: expected {want} got {got:?}"));
            }
        }
    }
    for src in [
        "f'[5]",
        "g′(n)",
        "(n*x + 1)'(4)",
        "x(g'(n))",
        r#"g'("a")"#,
        "Sum(g'(W))",
        "Sum(g'(U))",
        "Length(g'(U))",
    ] {
        assert!(
            matches!(validate_point_increment(&c, src, 2048), Ok(None)),
            "{src}"
        );
    }
    for src in ["f'", "f'(x)", "f'(x)+1", "x(g')", "g'(K)"] {
        if !matches!(
            validate_point_increment(&c, src, 2048),
            Ok(Some(PointIncrement::ConstantNaN))
        ) {
            failures.push(format!("{src}: expected a constant NaN"));
        }
    }
    assert!(point_increment_value(&c, "Sum(g'(Sequence(1,1000000)))").is_none());
    assert!(!matches!(
        validate_point_increment(&c, "g''(n)", 2),
        Ok(Some(_))
    ));
    assert_eq!(c.len(), len);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_derivative_in_a_zip_is_built_once_per_evaluation_and_tracks_edits() {
    let mut c=load("n = 2\nf(x) = n*x\ng(x) = x^3+n*x^2-1\nh(x) = x^5*sin(x)*exp(x)\nL = Sequence(k/8, k, 1, 8)\nV = Sequence(k/48, k, 1, 48)\nK = Sequence(k/16, k, 1, 16)").unwrap();
    // The pinned Desktop XML reader evaluates both spellings to the
    // same value at each n. Rebuilding the derivative for every row
    // used to run out of work only on the Zip form.
    for (stage, n) in [2., 1., 3.].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (f, l, values) in [
            ("f'", "V", [96., 48., 144.]),
            ("g''", "L", [59., 43., 75.]),
            ("g'", "K", [51.53125, 34.53125, 68.53125]),
            ("h'", "L", [26.78961012225485; 3]),
        ] {
            for source in [format!("Sum({f}({l}))"), format!("Sum(Zip({f}(k),k,{l}))")] {
                let before = geo_kernel::expr::work_done();
                let got = point_increment_value(&c, &source);
                let used = geo_kernel::expr::work_done() - before;
                assert!(
                    got.is_some_and(|x| (x - values[stage]).abs() <= 1e-9),
                    "{source} n={n}: {got:?}, {used} units"
                );
                assert!(used <= 2048, "{source} {used}");
            }
        }
    }
    let long = format!("h{}(1)", "'".repeat(40));
    let before = geo_kernel::expr::work_done();
    assert!(point_increment_value(&c, &long).is_none());
    assert!(geo_kernel::expr::work_done() - before <= 2049);
}

#[test]
fn a_named_primed_object_wins_only_on_an_exact_label_match() {
    let mut c =
        load("n = 2\nf(x) = n*x\nf'(x) = x^2+n\ng(x) = x^3-1\ng'(x) = x^2-1\nL = {1,2,3}").unwrap();
    for (stage, n) in [2., 1., 3.].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (src, want) in [
            ("f'(3)", [11., 10., 12.]),
            ("f’(3)", [2., 1., 3.]),
            ("f''(3)", [0.; 3]),
            ("f’’(3)", [0.; 3]),
            ("Sum(f'(L))", [20., 17., 23.]),
            ("g'(3)", [8.; 3]),
            ("g''(2)", [12.; 3]),
            ("g’(3)", [27.; 3]),
        ] {
            assert_eq!(
                point_increment_value(&c, src),
                Some(want[stage]),
                "{src} n={n}"
            );
        }
    }
}

#[test]
fn primed_step_functions_keep_intervals_and_distinguish_undefined_from_zero() {
    // Desktop reads the step from XML with n=2. The conditional switches
    // to the restricted function at n=1 and back again at n=3.
    let mut c = load(concat!(
        "n = 2\nf(x) = n*x^2\ng = Function(f, 1, 3)\nq = If(n>1,f,g)\n",
        "K = {0,2,4}\nh = DataFunction({0,1,2,3}, {1,n,4,8})\n",
        "d = Function({0,3,1,n,4,8})",
    ))
    .unwrap();
    let len = c.len();
    let nan = f64::NAN;
    for (stage, n) in [2., 1., 3.].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (src, want) in [
            ("g'(2)", [8., 4., 12.]),
            ("g'(0)", [nan; 3]),
            ("g''(1)", [4., 2., 6.]),
            ("Sum(g'(K))", [nan; 3]),
            ("IsDefined(g')", [1.; 3]),
            ("q'(0)", [0., nan, 0.]),
            ("q'(2)", [8., 4., 12.]),
            ("q''(1)", [4., 2., 6.]),
            ("Sum(q'(K))", [24., nan, 36.]),
            ("IsDefined(q')", [1.; 3]),
            ("d(1)", [2., 1., 3.]),
        ] {
            let got = point_increment_value(&c, src);
            let want = want[stage];
            assert!(
                got.is_some_and(|x| x == want || (x.is_nan() && want.is_nan())),
                "{src} n={n}: {got:?}"
            );
        }
        // The sampled function has no symbolic derivative. Another
        // prime differentiates the constant NaN to a numeric zero, even
        // outside the sampled interval. The function itself stays undefined.
        for f in ["h", "d"] {
            for (expr, want) in [
                (format!("{f}'(1)"), nan),
                (format!("{f}''(1)"), 0.),
                (format!("{f}'''(1)"), 0.),
                (format!("{f}''(7)"), 0.),
                (format!("Sum({f}'(K))"), nan),
                (format!("Sum({f}''(K))"), 0.),
                (format!("IsDefined({f}')"), 0.),
                (format!("IsDefined({f}'')"), 0.),
                (format!("IsDefined({f}''')"), 0.),
                (format!("IsDefined({f}''(1))"), 1.),
                (format!("IsDefined({f}'*n)"), 1.),
                (format!("IsDefined(x({f}'))"), 1.),
            ] {
                let got = point_increment_value(&c, &expr);
                assert!(
                    got.is_some_and(|x| x == want || (x.is_nan() && want.is_nan())),
                    "{expr} n={n}: {got:?}"
                );
            }
        }
        assert_eq!(c.len(), len);
    }
}

#[test]
fn checking_a_derivative_function_and_checking_its_value_are_different() {
    // Desktop with the fallback CAS checks a function of x differently
    // from a numeric call. Conditional functions have a fast derivative.
    let mut c = load(concat!(
        "n = 2\nf(x) = n*x\ng(x) = x^3+n*x^2-1\nh(x) = sin(n*x)\n",
        "p(x) = If(x < 2,x,n*x)\nq(x) = 1/(x-n)\ns(x) = If(x<2,sin(n*x),n*x)\n",
        "u(x) = exp(n*x)\nv(x) = n^x\nw(x) = abs(x-n)\nj = Function(h,1,3)\n",
        "d = Function({0,3,1,n,4,8})"
    ))
    .unwrap();
    for n in [2., 1., 3.] {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        geo_kernel::expr::without_cas(|| {
            for (name, expected) in [
                ("f", 1.),
                ("g", 1.),
                ("h", 0.),
                ("p", 1.),
                ("q", 0.),
                ("s", 1.),
                ("u", 0.),
                ("v", 0.),
                ("w", 0.),
                ("j", 1.),
                ("d", 0.),
            ] {
                for arg in ["", "(x)", "(x+n)", "(2*x)"] {
                    let src = format!("IsDefined({name}'{arg})");
                    assert_eq!(
                        point_increment_value(&c, &src),
                        Some(expected),
                        "{src} n={n}"
                    );
                }
                let src = format!("IsDefined({name}'(1))");
                assert_eq!(
                    point_increment_value(&c, &src),
                    // abs(x - n) has its corner at this sample when n = 1.
                    Some(if name == "d" || (name == "w" && n == 1.) {
                        0.
                    } else {
                        1.
                    }),
                    "{src} n={n}"
                );
                let src = format!("IsDefined({name}'(x)+1)");
                assert_eq!(point_increment_value(&c, &src), Some(1.), "{src} n={n}");
            }
        });
        if geo_kernel::giac_backend_active() {
            for src in ["IsDefined(h')", "IsDefined(p')", "IsDefined(q')"] {
                assert_eq!(point_increment_value(&c, src), Some(1.), "{src} n={n}");
            }
        }
    }
}

// Read from XML by the pinned Desktop after each edit to n. These
// are signed areas. Reversing either the bounds or the two functions
// reverses the sign, including when their graphs cross.
#[test]
fn definite_integrals_in_steps_consume_the_integrand_variable_only() {
    const NAN: f64 = f64::NAN;
    let mut c = load("n = 2\nf(x) = n*x\ng(x) = x^3+n*x^2-1\nh(x) = sin(n*x)\nA = (n,4)\nK = {1,n,3}\nq(x) = 1/(x-n)\np(x) = If(x < 2,x,n*x)\nb = n>1\nr(x) = x^2\nj(x) = If(x<=2,x,n*x)\nl(x) = If(x>2,n*x,x)\nm(x) = If(x>=2,n*x,x)\ns(x) = If(x<n,x,x^2)\nd(x) = If(x<2,n*x,x)\nu(x) = 1\nv(x) = 3\nw(x) = cos(0.001*x)").unwrap();
    let size = c.len();
    let mut failures = Vec::new();
    geo_kernel::expr::without_cas(|| {
        for (stage, n) in [2., 1., 3.].into_iter().enumerate() {
            c.set_number(c.id("n").unwrap(), n).unwrap();
            for (src, want) in [
                (
                    "Integral(NIntegral(f,0,1,4),2,0)",
                    [-4.666666666666667, -3.3333333333333335, -6.],
                ),
                (
                    "Integral(NIntegral(f,1,2,4),2,3)",
                    [7.333333333333334, 4.666666666666667, 10.],
                ),
                (
                    "Integral(NIntegral(f,0,1,4),0,n)",
                    [4.666666666666667, 1.1666666666666667, 16.5],
                ),
                (
                    "Integral(NIntegral(f,0,1,n),0,2)",
                    [4.666666666666667, NAN, 6.],
                ),
                ("Integral(NIntegral(f,2,1,0),0,2)", [NAN; 3]),
                ("Integral(NIntegral(f,0,1,2),1,3)", [NAN; 3]),
                (
                    "Integral(NIntegral(h,0,0,4),0,3)",
                    [1.5698538745825803, 2.85887999194013, 0.9542090556642869],
                ),
                (
                    "Integral(NIntegral(g,0,1,2),0,2)",
                    [4.266666666666667, 2.933333333333333, 5.6000000000000005],
                ),
                (
                    "Sum(Zip(Integral(NIntegral(f,0,1,4),0,k),k,K))",
                    [18., 9.833333333333336, 34.5],
                ),
                (
                    "If(IsDefined(Integral(NIntegral(f,0,1,n),0,2)),1,0)",
                    [1.; 3],
                ),
                ("Sum(Zip(NIntegral(g'(x),0,k),k,K))", [64., 40., 112.]),
                (
                    "Sum(Sequence(NIntegral(x*f'(x),0,k),k,1,3))",
                    [14., 7., 21.],
                ),
                ("NIntegral(g'(x),0,NIntegral(f'(x),0,1))", [16., 2., 54.]),
                (
                    "Sum(Sequence(If(k<n,NIntegral(g'(x),0,k),0),k,1,3))",
                    [3., 0., 24.],
                ),
                (
                    "Sum(Sequence(Sum(Zip(NIntegral(f'(x),j,k),k,K)),j,1,2))",
                    [6., 1., 15.],
                ),
                ("IsDefined(If(b,Derivative(h)))", [0.; 3]),
                ("IsDefined(If(b,f))", [1., 0., 1.]),
                ("IsDefined(If(b,h',f'))", [0., 1., 0.]),
                (
                    "Integral(NIntegral(h),0,1)",
                    [
                        -0.2273243567064205,
                        -0.8414709848078968,
                        -0.015680000895928737,
                    ],
                ),
                ("IsDefined(NIntegral(h))", [1.; 3]),
                ("IsDefined(NIntegral(q))", [0.; 3]),
                ("IsDefined(NIntegral(p))", [1.; 3]),
                (
                    "Integral(sin(0.0000001*x),-25000000,42000000)",
                    [-3108827.942062339; 3],
                ),
                (
                    "Integral(sin(0.0000001*x),0,20000000)",
                    [1.4161468365471425E7; 3],
                ),
                (
                    "Integral(sin(0.0000001*x),0,100000000)",
                    [1.8390715290764526E7; 3],
                ),
                ("IsDefined(Integral(NIntegral(q,0,3,n),0,n))", [1.; 3]),
                (
                    "Integral(NIntegral(q,0,3,1),0,0.5)",
                    [1.4313842672916746, 1.3457421775043268, 1.4557483439141892],
                ),
                (
                    "Integral(NIntegral(q,0,3,1),0,1)",
                    [2.6927307561858087, 2.0407408711372828, 2.8107913517401046],
                ),
                ("Integral(NIntegral(q,0,3,1),0,1.1)", [NAN; 3]),
                (
                    "Integral(NIntegral(q,0,3,1),0.2,0.6)",
                    [1.1095637716937952, 0.986963511014115, 1.1423148872506965],
                ),
                (
                    "Integral(NIntegral(q,0,3,1),0,0.05)",
                    [0.14935883382015566, 0.1486829935542772, 0.149576230604054],
                ),
                ("Integral(NIntegral(p,0,3,3),0,1)", [3.1675; 3]),
                (
                    "Integral(NIntegral(p,0,3,3),0,3)",
                    [14.669999999999998, 13.5025, 15.837499999999999],
                ),
                ("Integral(NIntegral(p,0,3,3),0,4)", [NAN; 3]),
                (
                    "Integral(NIntegral(h,0,3,3),0,3)",
                    [10.569853874582583, 11.85887999194011, 9.954209055664286],
                ),
                ("Integral(NIntegral(g,1,2,3),1,3)", [25.6, 19.6, 31.6]),
                (
                    "Integral(NIntegral(f,0,1,4),0,3)",
                    [12., 7.500000000000002, 16.5],
                ),
                ("IsDefined(Integral(q,0,1))", [1.; 3]),
                ("IsDefined(NIntegral(q,0,1))", [1., 0., 1.]),
                ("IsDefined(Integral(q,0,1,false))", [1.; 3]),
                ("IsDefined(NIntegral(q,0,1,false))", [1.; 3]),
                ("IsDefined(Integral(1/x,0,1))", [1.; 3]),
                ("IsDefined(IntegralBetween(q,f,0,1))", [1., 0., 1.]),
                ("IsDefined(IntegralBetween(q,f,0,1,false))", [1.; 3]),
                ("IsDefined(Integral(q,f,0,1,true))", [1., 0., 1.]),
                ("IsDefined(Integral(Derivative(q),0,1))", [0.; 3]),
                ("IsDefined(Integral(Derivative(h),0,n))", [0.; 3]),
                ("IsDefined(Integral(NIntegral(p,0,3,1),0,n))", [0., 1., 0.]),
                ("IsDefined(Integral(If(x<1,1),0,2))", [1.; 3]),
                ("IsDefined(Integral(p,0,1,0))", [1.; 3]),
                ("IsDefined(IntegralBetween(g,f,n,n,false))", [1.; 3]),
                ("IsDefined(Integral(1/0,0,n))", [1.; 3]),
                ("IsDefined(Integral(If(b,f),0,n))", [1., 0., 1.]),
                ("IsDefined(Integral(If(b,g),0,1))", [1., 0., 1.]),
                (
                    "Integral(NIntegral(p,0,3,1),0,1.05)",
                    [3.3438125000000003; 3],
                ),
                ("Integral(NIntegral(p,0,3,1),1,0)", [-3.1675; 3]),
                ("Integral(NIntegral(p,0,3,1),0,1.1)", [NAN; 3]),
                (
                    "Integral(NIntegral(q,0,3,1),0,1.05)",
                    [2.8067563907120885, 2.0409542574664625, 2.939876930154852],
                ),
                (
                    "Integral(NIntegral(q,0,3,1),1,0)",
                    [
                        -2.6927307561858087,
                        -2.0407408711372828,
                        -2.8107913517401046,
                    ],
                ),
                ("Integral(If(!b,f),0,1)", [NAN, 0.5, NAN]),
                ("Integral(If(b,f),1,1)", [0., NAN, 0.]),
                ("Integral(If(b,f),0,0,false)", [0., NAN, 0.]),
                ("Integral(Derivative(q),1,1)", [NAN; 3]),
                ("IsDefined(Integral(Derivative(h),0,0))", [0.; 3]),
                (
                    "Integral(NIntegral(p,0,0,3),0,3)",
                    [5.67, 4.5025, 6.837499999999999],
                ),
                ("Integral(f,n,0)", [-4., -0.5, -13.5]),
                ("Integral(f,1,n+2)", [15., 4., 36.]),
                (
                    "Integral(g,-1,n)",
                    [6.749999999999999, -1.3333333333333335, 44.],
                ),
                (
                    "NIntegral(h,0,n)",
                    [0.8268218108206168, 0.45969769413186046, 0.637043420729609],
                ),
                (
                    "NIntegral(q,n+1,5)",
                    [1.0986122886678933, 1.386294361119245, 0.6931471805598362],
                ),
                ("Integral(p,0,n+1)", [7.000000000000001, 2., 20.]),
                (
                    "IntegralBetween(r,f,0,x(A))",
                    [-1.3333333333333335, -0.16666666666666669, -4.5],
                ),
                (
                    "IntegralBetween(f,r,n+1,1)",
                    [0.6666666666666661, 0.833333333333333, -1.5],
                ),
                (
                    "Integral(r,0,x(Intersect(f,y=4)))",
                    [2.6666666666666665, 21.333333333333332, 0.7901234567901232],
                ),
                (
                    "Integral(r,Element(K,1),Element(K,2))",
                    [2.333333333333333, 0., 8.666666666666666],
                ),
                ("Integral(f,0,If(b,n,4))", [4., 8., 13.5]),
                ("Integral(r,0,3)", [9.; 3]),
                ("Integral(f, 2, 0)", [-4., -2., -6.]),
                (
                    "Integral(g, 0, n)",
                    [7.333333333333332, -0.41666666666666674, 44.25],
                ),
                (
                    "NIntegral(h, 0, pi)",
                    [-2.179917811255395E-17, 2.00000000007913, 0.6666666668370014],
                ),
                (
                    "NIntegral(h, n, 0)",
                    [
                        -0.8268218108206168,
                        -0.45969769413186046,
                        -0.637043420729609,
                    ],
                ),
                (
                    "IntegralBetween(f, g, 0, 1)",
                    [1.0833333333333335, 0.9166666666666667, 1.25],
                ),
                (
                    "IntegralBetween(f, g, n, 0)",
                    [3.333333333333332, -0.9166666666666667, 30.75],
                ),
                (
                    "If(n > 1, Integral(f, 0, n), Integral(f, n, 0))",
                    [4., -0.5, 13.5],
                ),
                ("Integral(f, Element(K, 1), Element(K, 2))", [3., 0., 12.]),
                ("Integral(g, x(A), y(A))", [95.33333333333333, 81.75, 79.75]),
                ("Integral(f,n,n,false)", [0.; 3]),
                ("Integral(f,0,n,false)", [NAN; 3]),
                ("Integral(f,0,n,b)", [4., NAN, 13.5]),
                ("NIntegral(f,0,n,false)", [NAN; 3]),
                ("Integral(7, 0, n)", [14., 7., 21.]),
                ("Integral(n, 1, n)", [2., 0., 6.]),
                ("Integral(x,0,n)", [2., 0.5, 4.5]),
                (
                    "Integral(g,0,n,true)",
                    [7.333333333333332, -0.41666666666666674, 44.25],
                ),
                (
                    "Integral(g,0,n,0)",
                    [-7.333333333333332, 0.41666666666666674, -44.25],
                ),
                ("Integral(g,0,1,n)", [7.416666666666665, 0., 44.]),
                (
                    "Integral(g,f,0,n)",
                    [3.333333333333332, -0.9166666666666667, 30.75],
                ),
                (
                    "IntegralBetween(g,1,0,n)",
                    [5.333333333333332, -1.4166666666666667, 41.25],
                ),
                (
                    "IntegralBetween(1,g,0,n)",
                    [-5.333333333333332, 1.4166666666666667, -41.25],
                ),
                ("IntegralBetween(f,g,0,n,false)", [NAN; 3]),
                ("IntegralBetween(f,0,n)", [4., 0.5, 13.5]),
                (
                    "Integral(g,x,0,n)",
                    [5.333333333333332, -0.9166666666666667, 39.75],
                ),
                (
                    "Integral(g,t,0,n)",
                    [5.333333333333332, -0.9166666666666667, 39.75],
                ),
                (
                    "Integral(1/x,1,n)",
                    [0.6931471805598362, 0., 1.0986122886678933],
                ),
                (
                    "Integral(sin(n*x),0,1)",
                    [0.7080734182735715, 0.45969769413186046, 0.6633308322165599],
                ),
                ("Integral(p,1,3)", [6.500000000000001, 4., 9.]),
                ("Integral(p,3,1)", [-6.500000000000001, -4., -9.]),
                ("Integral(f,1/0,n)", [NAN; 3]),
                ("Integral(f,0/0,n)", [NAN; 3]),
                ("Integral(q,n,n)", [0.; 3]),
                ("Integral(q,0,n)", [NAN; 3]),
                ("Integral(f,0,n+1)", [9., 2., 24.]),
                ("Integral(f,0,Element(K,n))", [4., 0.5, 13.5]),
                ("Integral(f,0,f(n))", [16., 0.5, 121.5]),
                ("Integral(f,0,g'(n))", [400., 12.5, 3037.5]),
                ("Integral(f,0,2,n>1)", [4., NAN, 6.]),
                ("Integral(7,0,2,false)", [NAN; 3]),
                ("Integral(f, g, n, 2, b)", [0., NAN, 26.75]),
                ("Integral(f, f, n, 2)", [0.; 3]),
                (
                    "Integral(x^2,n,2)",
                    [0., 2.333333333333333, -6.333333333333334],
                ),
                ("Integral(1/x,n,n)", [0.; 3]),
                ("Integral(g,(n+1),n,b)", [-27.916666666666668, NAN, -79.75]),
                ("Integral(g,true,n)", [7.416666666666665, 0., 44.]),
                (
                    "Integral(g,b,n)",
                    [7.416666666666665, -0.41666666666666674, 44.],
                ),
                ("Integral(f,1,b,n)", [2., -0.5, 10.]),
                ("IntegralBetween(f,g,n,2,n>1)", [0., NAN, 26.75]),
                ("Integral(1/x,-1,1)", [-9.71445146547012E-17; 3]),
                (
                    "Integral(q,0,2*n)",
                    [
                        -5.648259637780484E-15,
                        -5.648259637780484E-15,
                        2.0816681711721685E-17,
                    ],
                ),
                (
                    "Integral(q,0,2)",
                    [NAN, -5.648259637780484E-15, -1.0986122886678933],
                ),
                ("Integral(p,1,2)", [1.5; 3]),
                (
                    "Integral(p,2,3)",
                    [5.000000000000001, 2.5000000000000004, 7.500000000000001],
                ),
                ("IntegralBetween(f,g,n,n,false)", [NAN; 3]),
                ("Integral(f,0,0.000000001,false)", [0.; 3]),
                (
                    "Integral(t^2+n,0,n)",
                    [6.666666666666666, 1.3333333333333333, 18.],
                ),
                ("Integral(If(x<2,x,n*x),1,3)", [6.500000000000001, 4., 9.]),
                ("Integral(2*f,1,n)", [6., 0., 24.]),
                ("Integral(If(b,f,g),0,1)", [1., -0.41666666666666674, 1.5]),
                ("Sum(Sequence(Integral(f,0,k),k,1,n))", [5., 0.5, 21.]),
                ("Sum(Zip(Integral(f,0,k),k,K))", [14., 5.5, 28.5]),
                ("Integral(Integral(f,0,1),1,3)", [2., 1., 3.]),
                ("Integral(x*Integral(x,0,1),0,1)", [0.25; 3]),
                (
                    "Sum(Zip(Integral(sin(k*x),0,1),k,{1,2}))",
                    [1.167771112405432; 3],
                ),
                ("Integral(Sum(Zip(k*x,k,{1,2,3})),0,1)", [3.; 3]),
                ("Integral(1/x,0,1)", [NAN; 3]),
                ("Integral(If(x<1,x,n*x),0,2)", [3.5, 2., 5.]),
                ("Integral(x^2,0,-1)", [-0.3333333333333333; 3]),
                ("Integral(sin(x),0,pi)", [2.00000000007913; 3]),
                ("Integral(2x,0,n)", [4., 1., 9.]),
                // Derivatives, nested operations and variable binding.
                ("Integral(Derivative(f),0,1)", [2., 1., 3.]),
                ("Integral(Derivative(g,n),0,1)", [7., 2., 6.]),
                (
                    "Integral(Derivative(g,n-1),0,1)",
                    [3., -0.41666666666666674, 9.],
                ),
                ("IsDefined(Derivative(g,n-2))", [1., 0., 1.]),
                ("Integral(Derivative(g,4),0,1)", [0.; 3]),
                ("Integral(Derivative(r),n,0)", [-4., -1., -9.]),
                ("Integral(NDerivative(r),0,Element(K,2))", [4., 1., 9.]),
                ("Integral(Derivative(p),0,3)", [NAN; 3]),
                ("Integral(Derivative(q),0,1)", [NAN; 3]),
                ("IsDefined(Derivative(q))", [0.; 3]),
                ("IsDefined(If(b,Derivative(f)))", [1., 0., 1.]),
                ("Integral(Derivative(g,x,n),0,1)", [7., 2., 6.]),
                ("Integral(Derivative(g,t,2),0,1)", [7., 5., 9.]),
                ("Integral(Derivative(g,t),0,1)", [3., 2., 4.]),
                (
                    "Integral(Derivative(g,0),0,1)",
                    [-0.08333333333333337, -0.41666666666666674, 0.25],
                ),
                ("Integral(Derivative(g,1.4),0,1)", [3., 2., 4.]),
                ("IsDefined(Derivative(g,-1))", [0.; 3]),
                ("IsDefined(Derivative(g,0))", [1.; 3]),
                ("IsDefined(Integral(f))", [1.; 3]),
                ("IsDefined(NIntegral(f))", [1.; 3]),
                ("IsDefined(Integral(f,n))", [1.; 3]),
                (
                    "Integral(Integral(f),0,1)",
                    [0.3333333333333333, 0.16666666666666666, 0.5],
                ),
                ("Integral(Derivative(2*x+n),1,3)", [4.; 3]),
                ("Integral(Derivative(x^3+n*x^2-1),0,1)", [3., 2., 4.]),
                ("Integral(g'(x),0,1)", [3., 2., 4.]),
                ("Integral(g'(x),0,n)", [16., 2., 54.]),
                ("Integral(q',0,1)", [NAN; 3]),
                (
                    "Integral(NDerivative(q),0,1)",
                    [-0.4999999993877321, NAN, -0.16666666666614907],
                ),
                ("Integral(NDerivative(p),0,3)", [4., 3., 5.]),
                (
                    "Integral(p',0,3)",
                    [4.000000009999994, 3., 5.000000020000015],
                ),
                ("IsDefined(Derivative(h))", [0.; 3]),
                ("IsDefined(NDerivative(h))", [1.; 3]),
                ("IsDefined(Derivative(p))", [0.; 3]),
                ("IsDefined(NDerivative(p))", [1.; 3]),
                ("IsDefined(NDerivative(q))", [1.; 3]),
                ("IsDefined(Derivative(g,n))", [1.; 3]),
                ("IsDefined(Derivative(x^3+n))", [1.; 3]),
                ("IsDefined(Integral(q))", [0.; 3]),
                ("IsDefined(Integral(p))", [0.; 3]),
                ("IsDefined(Integral(h))", [0.; 3]),
                ("Integral(Derivative(h),0,1)", [NAN; 3]),
                (
                    "Integral(Derivative(h,0),0,1)",
                    [0.7080734182735715, 0.45969769413186046, 0.6633308322165599],
                ),
                ("Integral(Derivative(h,2),0,1)", [NAN; 3]),
                ("Integral(h'(x+1),0,1)", [NAN; 3]),
                (
                    "Integral(h'(n),0,1)",
                    [-1.3072872417272239, 0.5403023058681398, -2.7333907856540307],
                ),
                ("Integral(2+g',0,1)", [5., 4., 6.]),
                ("Integral(g'*2,0,1)", [6., 4., 8.]),
                ("Integral(g'(x)+1,0,1)", [4., 3., 5.]),
                (
                    "Integral(g'(x)^2,0,1)",
                    [13.133333333333333, 6.133333333333333, 22.8],
                ),
                ("Integral(Derivative(g)+1,0,1)", [4., 3., 5.]),
                ("Integral(1-Derivative(g),0,1)", [-2., -1., -3.]),
                ("Integral(2*Derivative(g),0,1)", [6., 4., 8.]),
                (
                    "Integral(Derivative(g)(x),0,1)",
                    [2.083333333333333, 1.4166666666666665, 2.75],
                ),
                (
                    "Integral(Derivative(g,n)(x),0,1)",
                    [4., 1.4166666666666665, 3.],
                ),
                ("Integral(g'(x+n),0,1)", [29., 10., 58.]),
                (
                    "Integral(2*f+g,0,1)",
                    [1.9166666666666665, 0.5833333333333333, 3.25],
                ),
                ("Integral((g*x+f)/2,0,1)", [0.6, 0.225, 0.975]),
                ("Integral(x(x),0,1)", [0.3333333333333333; 3]),
                ("Integral(f(g'),0,1)", [6., 2., 12.]),
                (
                    "Integral(sin(n*x),0,n+1)",
                    [0.019914856684182018, 1.416146836547143, 0.05204868042252381],
                ),
                (
                    "NIntegral(cos(n*x),0,n+1)",
                    [-0.13970774916516013, 0.909297426825682, -0.1788576393335511],
                ),
                (
                    "Sum(Sequence(Integral(x*Integral(f,0,k),0,1),k,1,3))",
                    [7., 3.5, 10.5],
                ),
                (
                    "Sum(Zip(Integral(x*Integral(f,0,k),0,1),k,K))",
                    [7., 2.75, 14.25],
                ),
                ("Integral(q'(x+n),0,1)", [NAN; 3]),
                ("Integral(Derivative(h)(x),0,1)", [NAN; 3]),
                ("Integral(If(n>1,g',f'),0,1)", [3., 1., 4.]),
                ("Integral(If(n>1,g'(x),f'(x)),0,1)", [3., 1., 4.]),
                ("Integral(If(n>1,h',g'),0,1)", [NAN, 2., NAN]),
                // The sampled transition of a prime can differ from the
                // algebraic split used for an explicit derivative.
                (
                    "Integral(p'(x),0,3)",
                    [4.000000009999994, 3., 5.000000020000015],
                ),
                ("Integral(p'(x),0,4)", [6., 4., 7.999999999999998]),
                ("Integral(p',2,3)", [2., 1., 2.9999999999999996]),
                ("Integral(p',0,2)", [2.; 3]),
                (
                    "Integral(j',0,3)",
                    [3.9999999899882823, 3., 4.999999979976565],
                ),
                ("Integral(j'(x),0,4)", [6., 4., 7.999999999999998]),
                ("Integral(j',2,3)", [2., 1., 2.9999999999999996]),
                ("Integral(j',0,2)", [2.; 3]),
                ("Integral(NDerivative(j),0,3)", [4., 3., 5.]),
                (
                    "Integral(l',0,3)",
                    [3.9999999899882823, 3., 4.999999979976565],
                ),
                (
                    "Integral(m',0,3)",
                    [4.000000009999988, 3., 5.000000019999998],
                ),
                (
                    "Integral(d',0,3)",
                    [4.999999990000006, 3., 6.999999979999983],
                ),
                ("Integral(d',0,2)", [4., 2., 5.999999999999999]),
                (
                    "Integral(s',0,3)",
                    [7.000000030000024, 9.000000010011718, 3.],
                ),
                ("Integral(p',1,3)", [3., 2., 3.999999999999999]),
                (
                    "Integral(p',1,4)",
                    [5.000000010011718, 3., 7.000000020023434],
                ),
                ("Integral(p',0,8)", [14., 8., 19.999999999999996]),
                (
                    "Integral(p',1.999999999,3)",
                    [2.000000002, 1.000000001, 3.000000003],
                ),
                (
                    "Integral(p',1.9,2.1)",
                    [
                        0.30000000000000027,
                        0.20000000000000018,
                        0.40000000000000024,
                    ],
                ),
                ("Integral(j',0,8)", [14., 8., 19.999999999999996]),
                (
                    "Integral(s',0,6)",
                    [34.000000030000024, 36.00000001001172, 30.],
                ),
                (
                    "Integral(s',0,3.5)",
                    [10.250000030035153, 12.25000001, 6.25000005000004],
                ),
                // Numeric intervals retain their starting value and domain.
                // The quadrature compares absolute errors in the original scale.
                ("Integral(NIntegral(2x,0,5,1),0,1)", [5.333333333333334; 3]),
                (
                    "Integral(NIntegral(f,0,5,1),0,1)",
                    [5.333333333333334, 5.166666666666666, 5.5],
                ),
                (
                    "NIntegral(NIntegral(f,0,5,1),0,1)",
                    [5.333333333333334, 5.166666666666666, 5.5],
                ),
                ("Integral(NIntegral(f,0,5,1),0,2)", [NAN; 3]),
                ("IsDefined(NIntegral(f,0,5,1))", [1.; 3]),
                (
                    "Integral(NIntegral(f,0,0,1),0,1)",
                    [0.3333333333333333, 0.16666666666666666, 0.49999999999999994],
                ),
                ("Integral(cos(0.001*x),0,10000)", [-544.0211108893698; 3]),
                ("Integral(w,0,10000)", [-544.0211108893698; 3]),
                ("Integral(cos(0.0001*x),0,100000)", [-5440.211108893693; 3]),
                (
                    "Integral(cos(0.0000001*x),0,100000000)",
                    [-5440211.108893702; 3],
                ),
                (
                    "Sum(Zip(Integral(cos(k*x),0,1),k,{1,2}))",
                    [1.296119698220738; 3],
                ),
                (
                    "Sum(Sequence(Integral(Derivative(k*x^2),0,1),k,1,3))",
                    [6.; 3],
                ),
                (
                    "Integral(sin(Integral(x+1,0,1)*x),sin(Integral(x+2,0,1)*x),0,1)",
                    [-0.10094891400003281; 3],
                ),
                ("Integral(If(x<1,u,v),0,2)", [3.9999999999999996; 3]),
                ("Integral(If(x<n,u,v),0,2)", [2., 3.9999999999999996, 2.]),
                (
                    "Integral(If(x<n,u(x),v(x)),0,2)",
                    [2., 3.9999999999999996, 2.],
                ),
                ("Integral(If(x<1,1,3),0,2)", [3.9999999999999996; 3]),
                (
                    "Integral(sin(Integral(x+1,0,1)*x),0,1)",
                    [0.6195085322215454; 3],
                ),
                (
                    "Integral(sin(Integral(x+2,0,1)*x),0,1)",
                    [0.7204574462215783; 3],
                ),
                ("Integral(If(x<1,x,x^2),0,2)", [2.8333333333333335; 3]),
            ] {
                let before = geo_kernel::expr::work_done();
                let got = point_increment_value(&c, src);
                let work = geo_kernel::expr::work_done() - before;
                let want = want[stage];
                if !(got.is_some_and(|x| (x - want).abs() <= 1e-9 || (x.is_nan() && want.is_nan()))
                    && matches!(validate_point_increment(&c, src, 2048), Ok(Some(_)))
                    && work <= 2048)
                {
                    failures.push(format!(
                        "n={n} {src}: expected {want} got {got:?}, work {work}"
                    ));
                }
            }
            assert_eq!(size, c.len());
        }
        for src in [
            "Integral(f,A,n)",
            "IsDefined(Integral(f,1))",
            "Integral(f(Derivative(g)),0,1)",
            "Derivative(n)",
            "Derivative(7)",
            "Derivative(g,1,2)",
            "Integral(f,0,x)",
            "Integral(f,0)",
            "Integral(f,1)",
            "Integral(g,0,1,1,1)",
            "Integral(b,0,n)",
            "NIntegral(f,g,0,n)",
            "NIntegral(f,x,0,n)",
            "Length(Integral(f,K,n))",
            "Length(Integral(f,0,K))",
        ] {
            assert!(
                matches!(validate_point_increment(&c, src, 2048), Ok(None)),
                "{src}"
            );
        }
        for src in [
            "Derivative(g)(n)",
            "Derivative(g,x)",
            "NDerivative(f)",
            "Integral(f)",
            "Integral(f,x)",
            "Integral(f,n)",
            "IntegralBetween(f)",
            "NIntegral(f)",
            "NIntegral(g,0,n,0)",
        ] {
            assert!(
                matches!(
                    validate_point_increment(&c, src, 2048),
                    Ok(Some(PointIncrement::ConstantNaN))
                ),
                "{src}"
            );
        }
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A shade-only integral and a completely undefined one both have
/// numeric value NaN. Only the former passes IsDefined. A missing bound
/// on the next edit leaves the previous status until a file is opened.
#[test]
fn a_step_keeps_the_last_special_integral_until_inputs_return_or_reload() {
    geo_kernel::expr::without_cas(|| {
        for (src, want) in [
            ("IsDefined(Integral(q,z_1,n))", [0., 1., 1., 0.]),
            ("IsDefined(Integral(If(b,1/x),0,1))", [1., 1., 1., 1.]),
            ("IsDefined(Integral(If(b,c),0,1))", [1., 1., 1., 1.]),
            ("IsDefined(Integral(If(b,f),0,1))", [1., 0., 1., 1.]),
        ] {
            for repaint in [true, false] {
                let mut c = load("n = 2\nf(x) = n*x\nA = (n,4)\nq(x) = 1/(x-n)\nb = n>1\nz_1 = sqrt(1-n)\nc(x) = sqrt(x-n)").unwrap();
                let a = c.id("A").unwrap();
                let n = c.id("n").unwrap();
                let mut style = c.appearance(a).clone();
                style
                    .file_tags
                    .insert("incrementY".into(), vec![("val".into(), src.into())]);
                c.set_appearance(a, style).unwrap();
                let check = |c: &geo_kernel::Construction, stage: usize| {
                    assert_eq!(
                        c.vertical_increment(a, src),
                        Some(want[stage]),
                        "{src} at {stage}"
                    );
                };
                if repaint {
                    check(&c, 0);
                }
                c.set_number(n, 1.).unwrap();
                if repaint {
                    check(&c, 1);
                }
                c.set_number(n, 3.).unwrap();
                check(&c, 2);
                c.reload_anonymous_placements();
                check(&c, 3);
                c.set_number(n, 1.).unwrap();
                check(&c, 1);
                c.reload_anonymous_placements();
                assert_eq!(
                    c.vertical_increment(a, src),
                    Some(f64::from(src.contains("z_1"))),
                    "{src}"
                );
            }
        }
    });
}

#[test]
fn undefined_functions_are_checked_before_equal_bounds_in_both_positions() {
    let mut c = load(
        "n = 2\nb = n>1\nf(x) = n*x\nu(x) = If(b,x)\nv(x) = If(b,f)\nw(x) = If(n<1,f)\nt(x) = ?",
    )
    .unwrap();
    geo_kernel::expr::without_cas(|| {
        for n in [2., 1., 3.] {
            c.set_number(c.id("n").unwrap(), n).unwrap();
            for label in ["u", "v", "w", "t"] {
                let defined = n > 1. && matches!(label, "u" | "v");
                for src in [
                    format!("Integral({label},1,1)"),
                    format!("Integral({label},1,1,false)"),
                    format!("IntegralBetween({label},f,1,1)"),
                    format!("IntegralBetween(f,{label},1,1)"),
                ] {
                    let actual = point_increment_value(&c, &src).unwrap();
                    assert!(
                        if defined {
                            actual == 0.
                        } else {
                            actual.is_nan()
                        },
                        "{src} at {n} gave {actual}"
                    );
                }
                for (bounds, expected) in [("0,1", defined), ("1,1,false", true)] {
                    let src = format!("IsDefined(Integral({label},{bounds}))");
                    assert_eq!(
                        point_increment_value(&c, &src),
                        Some(f64::from(expected)),
                        "{src} at {n}"
                    );
                }
            }
        }
    });
}

#[test]
fn a_refused_quadrature_stops_sampling_and_releases_the_shared_budget() {
    let c = load("n = 3\nh(x) = sin(n*x)\ng(x) = x^3+n*x^2-1").unwrap();
    let init = c.len();
    geo_kernel::expr::without_cas(|| {
        for src in [
            "Integral(h,0,300)",
            "Integral(sin(x*1000000),1,2)",
            "IsDefined(Integral(sin(100000*x),1,1000))",
            "Integral(Derivative(g,1000000000),0,1)",
            "Integral(Sum(Zip(x*k,k,Sequence(1,2000))),0,1)",
        ] {
            let before = geo_kernel::expr::work_done();
            assert_eq!(point_increment_value(&c, src), None, "{src}");
            // The final sample charges at most one function call
            // past the deadline. No further interval is evaluated.
            let used = geo_kernel::expr::work_done() - before;
            assert!(used <= 2048 + 4, "{src}: {used}");
            assert_eq!(point_increment_value(&c, "Integral(g,1,1)"), Some(0.));
        }
        let m = load("a = Integral(sin(x^2),0,10)").unwrap();
        let geo_kernel::Value::Number(v) = m.value(m.id("a").unwrap()) else {
            panic!()
        };
        assert!((v - 0.5836709001935538).abs() <= 1e-9, "{v}");
    });
    assert_eq!(c.len(), init);
}

#[test]
fn failed_step_derivatives_survive_removing_the_reader_and_rebind_before_an_edit() {
    // Desktop 112919f. No point is required to keep the key on q.
    const S: &str = "IsDefined(Integral(Derivative(q),0,a))";
    const KEY: &str = "Derivative[1 / (x - n),x,1]";
    let attach = |c: &mut geo_kernel::Construction, source: &str| {
        let id = c.id("A").unwrap();
        let mut style = c.appearance(id).clone();
        style
            .file_tags
            .insert("incrementY".into(), vec![("val".into(), source.into())]);
        c.set_appearance(id, style).unwrap();
    };
    geo_kernel::expr::without_cas(|| {
        for detach in [false, true] {
            let mut c = load("n = 2\nb = 1\na = sqrt(b)\nq(x) = 1/(x-n)\nA = (n,4)").unwrap();
            let id = c.id("A").unwrap();
            let q = c.id("q").unwrap();
            attach(&mut c, S);
            assert_eq!(c.vertical_increment(id, S), Some(0.));
            assert_eq!(c.nan_cas_keys(q), [KEY]);
            if detach {
                attach(&mut c, "1");
                assert_eq!(c.nan_cas_keys(q), [KEY]);
                attach(&mut c, S);
                assert_eq!(c.vertical_increment(id, S), Some(0.));
            }
            c.reload_anonymous_placements();
            assert_eq!(c.vertical_increment(id, S), Some(1.));
            c.set_number(c.id("b").unwrap(), -1.).unwrap();
            assert_eq!(c.vertical_increment(id, S), Some(1.));
            c.set_number(c.id("b").unwrap(), 1.).unwrap();
            assert_eq!(c.vertical_increment(id, S), Some(1.));
            attach(&mut c, "IsDefined(Derivative(q))");
            assert_eq!(
                c.vertical_increment(id, "IsDefined(Derivative(q))"),
                Some(0.)
            );
        }
        let mut c = load("m = 2\na = 1\nq(x) = 1/(x-m)\nA = (m,4)").unwrap();
        let q = c.id("q").unwrap();
        assert_eq!(
            c.remember_nan_cas(q, KEY),
            Some(geo_kernel::algo::calculus::NanCasState::Inactive)
        );
        attach(&mut c, S);
        assert_eq!(c.vertical_increment(c.id("A").unwrap(), S), Some(0.));
        assert_eq!(c.nan_cas_keys(q), [KEY, "Derivative[1 / (x - m),x,1]"]);
        attach(&mut c, "1");
        assert_eq!(c.nan_cas_keys(q), [KEY, "Derivative[1 / (x - m),x,1]"]);
    });
}

#[test]
fn derivative_results_evict_the_oldest_request_per_function() {
    use geo_kernel::algo::calculus::{MAX_CAS_KEY_BYTES, MAX_CAS_RESULTS};
    geo_kernel::expr::without_cas(|| {
        let mut c = load("n = 2\nh(x) = sin(n*x)\ng(x) = cos(n*x)").unwrap();
        let h = c.id("h").unwrap();
        let key = |i| format!("Derivative[sin(n x),x,{i}]");
        let first = format!("Derivative[{},x,1]", "t".repeat(MAX_CAS_KEY_BYTES));
        assert!(c.remember_nan_cas(h, &first).is_none());
        assert_eq!(MAX_CAS_RESULTS, 100);
        for i in 1..=102 {
            let name = format!("P_{i}");
            geo_kernel::script::exec(&mut c, &format!("{name} = (1,1)")).unwrap();
            let id = c.id(&name).unwrap();
            let mut style = c.appearance(id).clone();
            let source = if i == 102 { "g" } else { "h" };
            let src = format!("Defined[Derivative[{source},{i}]]");
            style
                .file_tags
                .insert("incrementY".into(), vec![("val".into(), src)]);
            c.set_appearance(id, style).unwrap();
        }
        let mut keys: std::collections::VecDeque<_> = (2..=101).map(key).collect();
        assert_eq!(keys, c.nan_cas_keys(h));
        assert_eq!(
            c.nan_cas_keys(c.id("g").unwrap()),
            ["Derivative[cos(n x),x,102]"]
        );
        // XML handler inserts the stored keys in lexicographic order.
        // Querying 1 removes 100, later queries can evict more old keys.
        keys.make_contiguous().sort_unstable();
        for i in 1..=101 {
            if !keys.contains(&key(i)) {
                keys.pop_front();
                keys.push_back(key(i));
            }
        }
        c.reload_anonymous_placements();
        assert_eq!(keys, c.nan_cas_keys(h));
    });
}

#[test]
fn steps_integrate_quadratic_phases_and_endpoint_radicals_with_the_desktop_rule() {
    // Desktop 112919f. Some results (e.g. cos(x^2) at 10) differ from
    // the exact Fresnel integral by more than the comparison tolerance.
    const NAN: f64 = f64::NAN;
    let mut c = load("n = 2\nc(x) = sqrt(x-n)\no(x) = sin(x^2)\ns(x) = cos(x^2)\nj(x) = sqrt(n-x)\nk(x) = sqrt(x)").unwrap();
    let n = c.id("n").unwrap();
    for (stage, number) in [2., 1., 3.].into_iter().enumerate() {
        c.set_number(n, number).unwrap();
        for (src, want) in [
            ("Integral(sin(x^2),0,-12)", [-0.590431598432836; 3]),
            (
                "Integral(sin(x^2),-5.2031884621828794,1.9963744143024087)",
                [1.4671949499145613; 3],
            ),
            (
                "Integral(cos(x^2),-18.259990327060223,15.120509373955429)",
                [1.2859229838380222; 3],
            ),
            (
                "Integral(sin(x^2),-5.184811180457473,1.718694757670164)",
                [1.5318033327593334; 3],
            ),
            (
                "Integral(sin(x^2),4.151422040304169,8.836167227244005)",
                [0.04169856431500852; 3],
            ),
            (
                "Integral(sin(x^2),0,8.96787654608488)",
                [0.60986371301322; 3],
            ),
            (
                "Integral(sin(x^2),-1.7845856584608555,12.164509012363851)",
                [1.5602806119152004; 3],
            ),
            (
                "Integral(cos(x^2),-1.398253047838807,5.042997673153877)",
                [1.6044226571884586; 3],
            ),
            (
                "Integral(sin(x^2),-0.41961558628827333,5.355125945061445)",
                [0.7376761033228025; 3],
            ),
            ("Integral(sin(x^2),0,2)", [0.8047764803162921; 3]),
            ("Integral(sin(x^2),0,3)", [0.7735625265774915; 3]),
            ("Integral(sin(x^2),0,5)", [0.5279172814456687; 3]),
            ("Integral(sin(x^2),0,10)", [0.5836709001935538; 3]),
            ("Integral(sin(x^2),0,13)", [0.5960149766566831; 3]),
            ("Integral(sin(x^2),0,16)", [0.6279614989998695; 3]),
            ("Integral(sin(x^2),0,20)", [0.6398160064398044; 3]),
            ("Integral(cos(x^2),0,2)", [0.46146146968069723; 3]),
            ("Integral(cos(x^2),0,3)", [0.7028635577450626; 3]),
            ("Integral(cos(x^2),0,4)", [0.5944603275070881; 3]),
            ("Integral(cos(x^2),0,10)", [0.6011251833316769; 3]),
            ("Integral(cos(x^2),0,16)", [0.5954346033939961; 3]),
            ("Integral(cos(x^2),0,20)", [0.6054005980225263; 3]),
            ("NIntegral(o,-9,9)", [1.1674573274733402; 3]),
            ("NIntegral(o,-4,9)", [1.3308625060312647; 3]),
            ("NIntegral(s,-4,9)", [1.1858614091411976; 3]),
            ("NIntegral(o,10,1)", [-0.27340259824765284; 3]),
            ("NIntegral(s,0.1,10.2)", [0.5092697612328335; 3]),
            (
                "NIntegral(o,n,10)",
                [
                    -0.22110558942626307,
                    0.27340259824765284,
                    -0.18989162696446926,
                ],
            ),
            (
                "NIntegral(s,n,10)",
                [
                    0.1396637224349035,
                    -0.30339905300298103,
                    -0.10173837291501885,
                ],
            ),
            ("Integral(c,1,4)", [NAN, 3.4641016151380724, NAN]),
            ("Integral(c,n,n+1)", [0.6666666666671498; 3]),
            (
                "Integral(c,n,5)",
                [3.464101615138073, 5.333333333333821, 1.8856180831646108],
            ),
            (
                "Integral(c,n,100)",
                [646.7670025252958, 656.6917084903696, 636.8928045161485],
            ),
            (
                "Integral(j,-1,n)",
                [3.4641016151380724, 1.885618083164611, 5.3333333333338215],
            ),
            ("Integral(j,n,n-3)", [-3.4641016151380724; 3]),
            (
                "Integral(k,0,n)",
                [1.885618083164611, 0.6666666666671499, 3.4641016151380724],
            ),
            ("Integral(k,0,100)", [666.666666666667; 3]),
            ("Integral(sqrt(x),0,1)", [0.6666666666671499; 3]),
            (
                "Integral(sqrt(x-n),n,2*n)",
                [1.8856180831646108, 0.6666666666671498, 3.464101615138073],
            ),
            (
                "Integral(sqrt(n-x),0,n)",
                [1.8856180831646108, 0.6666666666671499, 3.4641016151380724],
            ),
            ("Integral(sin(x^2),-10,10)", [1.1673418003871026; 3]),
            (
                "Integral(cos(x^2),-0.001,0.001)",
                [0.0019999999999998005; 3],
            ),
            (
                "Integral(sin(x^2),0,10.026513098524001)",
                [0.5767929813628583; 3],
            ),
            ("Integral(sin(x^2),100,100.01)", [-0.008131354932762888; 3]),
            ("Integral(cos(x^2),100,100.01)", [-0.0021646880853470308; 3]),
            ("Integral(sin(x^2),-50,50)", [1.2381202376639067; 3]),
            ("Integral(cos(x^2),-50,50)", [1.2403085491389896; 3]),
            ("Integral(sin(x^2),1,5)", [0.21764897879175382; 3]),
            ("Integral(sin(x^2),-1,4)", [1.0574021464016665; 3]),
            ("Integral(cos(x^2),-1,2)", [1.365985700824667; 3]),
            ("Integral(sin(x^2),0.1,1.3)", [0.5955194381307017; 3]),
            ("Integral(cos(x^2),0,4.75)", [0.5717646344256357; 3]),
            ("Integral(sin(x^2),0,3.8)", [0.6614858320879959; 3]),
            ("Integral(cos(x^2),0,5.25)", [0.6901098954371433; 3]),
            ("Integral(cos(x^2),0,5.5)", [0.5425759882624973; 3]),
            ("Integral(sin(x^2),0,6.5)", [0.6399177180672532; 3]),
            ("Integral(cos(x^2),0.1,9.3)", [0.4731187415620702; 3]),
            ("Integral(cos(x^2),0.1,5.2)", [0.6179124524742745; 3]),
            ("Integral(cos(x^2),2,2.25)", [-0.04543578694841114; 3]),
            ("Integral(cos(x^2),0.015,2.575)", [0.6639484777933344; 3]),
            ("Integral(cos(x^2),2.1,2.5)", [0.19224142134517208; 3]),
            ("Integral(sin(x^2),3,2)", [0.031213962534099964; 3]),
        ] {
            let got = point_increment_value(&c, src)
                .unwrap_or_else(|| panic!("{src} exceeded work at {number}"));
            let expected: f64 = want[stage];
            assert!(
                (got - expected).abs() <= 1e-9 || (got.is_nan() && expected.is_nan()),
                "{src} at {number}: {got} vs {expected}"
            );
        }
    }
}
