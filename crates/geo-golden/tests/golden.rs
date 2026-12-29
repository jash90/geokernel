//! Loads every golden file, replays each case on `geo-kernel` and compares.

use geo_golden::{gaps, model, repo_root, report};
use geo_kernel::{script, Construction, Def, Error, Kind, Value};

/// Number of cases recorded by `ggb-harness` so far. Raise it when adding cases,
/// so that losing a file is noticed.
const MIN_GOLDEN_CASES: usize = 16335;

// Parse the corpus once per test binary. Platform-specific adjustments
// must stay local to the full replay so focused tests see the recordings.
static CASES: std::sync::LazyLock<Vec<model::Case>> = std::sync::LazyLock::new(|| {
    model::load_all(&repo_root()).unwrap_or_else(|e| panic!("golden data:\n{e}"))
});

fn selected_cases(matches: impl Fn(&model::Case) -> bool) -> Vec<model::Case> {
    CASES.iter().filter(|case| matches(case)).cloned().collect()
}

#[test]
fn fractional_part_matches_the_active_desktop_cas() {
    let cases = selected_cases(|case| {
        case.id.starts_with("parsefunctions-fractional")
            || case.id.starts_with("parsefunctions-casreuse-")
            || case.id.starts_with("parsefunctions-caslifetime-")
            || case.id.starts_with("parsefunctions-casconstants-")
            || case.id.starts_with("parsefunctions-casrename-")
            || case.id.starts_with("parsefunctions-casbindings-")
    });
    assert_eq!(cases.len(), 189);
    let r = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(r.failures.is_empty(), "{}", r.failures.join("\n"));
}

#[test]
fn list_loci_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("locuslist-"));
    assert_eq!(cases.len(), 3);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn fit_lines_match_raw_geogebra_coefficients() {
    let cases = selected_cases(|case| case.id.starts_with("statistics-fitline"));
    assert_eq!(cases.len(), 17);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
    assert!(report.scale_agree > 0);
    assert_eq!(report.scale_disagree, 0, "{}", report.summary());
}

#[test]
fn paired_statistics_match_geogebra() {
    let ids = [
        "statistics-pairedstats-001",
        "statistics-pairedstats-002",
        "statistics-pairedalias-001",
        "statistics-pairedpoints-001",
        "statistics-pairedsamples-001",
        "statistics-pairedmissing-001",
        "statistics-pairedgeometry-001",
        "statistics-pairedselection-001",
        "statistics-pairedkindfreeze-001",
        "statistics-pairedwideindex-001",
        "statistics-pairedelementtypes-001",
        "statistics-pairedmixedrow-001",
        "statistics-pairedroworigin-001",
        "statistics-pairedrowcopies-001",
        "statistics-pairedrowdepth-001",
        "statistics-pairedcommanddeps-001",
        "statistics-pairedrowrounding-001",
    ];
    let cases = selected_cases(|case| ids.contains(&case.id.as_str()));
    assert_eq!(cases.len(), ids.len());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn x_moments_match_geogebra() {
    let ids = [
        "statistics-centeredmoments-001",
        "statistics-centeredmoments-002",
        "statistics-momentsedges-001",
        "statistics-momentsangles-001",
        "statistics-momentsdispatch-001",
        "statistics-momentsgeometry-001",
        "statistics-momentsfallback-001",
    ];
    let cases = selected_cases(|case| ids.contains(&case.id.as_str()));
    assert_eq!(cases.len(), ids.len());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn percentile_matches_geogebra() {
    let ids = [
        "statistics-percentileraw-001",
        "statistics-percentileweighted-001",
        "statistics-percentileundefined-001",
        "statistics-percentilesamples-001",
        "statistics-percentileround-001",
        "statistics-percentilegeometry-001",
    ];
    let cases = selected_cases(|case| ids.contains(&case.id.as_str()));
    assert_eq!(cases.len(), ids.len());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn statistics_followup_matches_geogebra() {
    let ids = [
        "statistics-nextlists-001",
        "statistics-nextedges-001",
        "statistics-nextvariadic-001",
        "statistics-nextkinds-001",
        "statistics-nextedit-001",
        "statistics-nextpoints-001",
        "statistics-nextreject-001",
        "statistics-nextreject-002",
        "statistics-nextsegmentprecision-001",
        "statistics-nextundefinedboolean-001",
    ];
    let cases = selected_cases(|case| ids.contains(&case.id.as_str()));
    assert_eq!(cases.len(), ids.len());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn distribution_cache_edits_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("probability-distcachemoves-"));
    assert_eq!(cases.len(), 6);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn table_default_cells_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("tabledefaults-"));
    assert_eq!(cases.len(), 4);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn cells_with_equations_match_geogebra() {
    // Lines and conics of an equation typed into a cell, dragged, filled,
    // copied and pasted, formulas pasted after their cell was deleted, the
    // cells an equation holds and their locks, and names written together.
    let topics = [
        "equation",
        "glued",
        "split",
        "deletedcopy",
        "heldcells",
        "filelock",
    ]
    .map(|topic| format!("spreadsheet-{topic}"));
    let cases = selected_cases(|case| topics.iter().any(|topic| case.id.starts_with(topic)));
    assert_eq!(cases.len(), 662);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// The flags of the objects in cells, and the order in which a fill makes them.
#[test]
fn the_objects_of_cells_are_drawn_as_in_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("spreadsheet-drawn"));
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn spreadsheet_closing_regressions_match_geogebra() {
    let ids = [
        "spreadsheet-barerange-001",
        "spreadsheet-circularedit-001",
        "spreadsheet-clearrangemember-001",
        "spreadsheet-filloverlapbudget-001",
        "spreadsheet-liverangefill-001",
        "spreadsheet-radianmodelist-001",
        "spreadsheet-rangefillformula-001",
        "spreadsheet-rangefillnamedlist-001",
        "spreadsheet-scientificinput-001",
        "spreadsheet-segmentreload-001",
        "spreadsheet-sliderassignment-001",
        "spreadsheet-visibilityshow-001",
    ];
    let cases = selected_cases(|case| ids.contains(&case.id.as_str()));
    assert_eq!(cases.len(), ids.len());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn set_operators_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("setops-"));
    assert_eq!(cases.len(), 27);
    let gaps: gaps::Gaps = gaps::load()
        .unwrap()
        .into_iter()
        .filter(|(id, _)| id.starts_with("setops-"))
        .collect();
    let report = report::evaluate(&cases, &gaps);
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn line_operators_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("lineops-"));
    assert_eq!(cases.len(), 27);
    let gaps: gaps::Gaps = gaps::load()
        .unwrap()
        .into_iter()
        .filter(|(id, _)| id.starts_with("lineops-"))
        .collect();
    let report = report::evaluate(&cases, &gaps);
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// Every animated object makes the steps of the reference at a fixed frame
/// rate: the four types, speeds read from objects, random sliders with a
/// seed, points on paths, angles, the order of the objects, a locus and
/// degenerate intervals (`cases/animationsteps.json`).
#[test]
fn animation_steps_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("animationsteps-"));
    assert_eq!(cases.len(), 32);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn function_texts_match_geogebra() {
    let cases = selected_cases(|case| {
        case.id.starts_with("functexts-") || case.id == "multivariabletext-value-001"
    });
    assert_eq!(cases.len(), 118);
    let gaps: gaps::Gaps = gaps::load()
        .unwrap()
        .into_iter()
        .filter(|(id, _)| id.starts_with("functexts-"))
        .collect();
    let report = report::evaluate(&cases, &gaps);
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn homogeneous_point_cases_agree() {
    let ids = [
        "vector-ray-008",
        "vector-rawscale-008",
        "vector-rawscale-009",
        "predicates-infinity-001",
        "predicates-homogeneous-001",
        "points-infinity-001",
    ];
    let cases = selected_cases(|case| ids.contains(&case.id.as_str()));
    assert_eq!(cases.len(), ids.len());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn projective_update_cases_agree() {
    let cases = selected_cases(|case| {
        case.id.contains("-projectiveupdates-")
            || matches!(
                case.id.as_str(),
                "points-infinityedit-007"
                    | "points-isolatedprojection-001"
                    | "locus-samplingbudget-001"
            )
    });
    assert_eq!(cases.len(), 16);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn outlying_intersections_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("outlying-"));
    assert_eq!(cases.len(), 18);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn limited_and_compound_paths_match_geogebra() {
    let cases = selected_cases(|case| {
        case.id == "arcs-points-004"
            || case.id.starts_with("listpathcopies-")
            || case.id.starts_with("partmatrices-")
    });
    assert_eq!(cases.len(), 5);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn inline_curve_operands_survive_a_snapshot() {
    use geo_app_core::workbench::Workbench;
    use geo_kernel::Value;

    let document = Workbench::from_script(
        "k = 3\nn = Length(Curve(k*t, 4*t, t, 0, 10), 2, 3)\n\
         g = Tangent((0, 1), Curve(cos(z), sin(z), z, 0, π))",
    )
    .unwrap();
    let mut restored = Workbench::from_script(&document.snapshot_text()).unwrap();
    let tangent = |c: &geo_kernel::Construction| c.value(c.id("g").unwrap());
    let line = tangent(document.construction());
    assert!(matches!(line, Value::Line { .. }));
    assert_eq!(tangent(restored.construction()), line);

    restored.run_line("k = 0").unwrap();
    let c = restored.construction();
    let Value::Number(length) = c.value(c.id("n").unwrap()) else {
        panic!("the length is undefined after reopening");
    };
    assert!((length - 4.0).abs() < 1e-8);
}

#[test]
fn infinite_path_coordinates_survive_a_snapshot() {
    use geo_app_core::workbench::Workbench;
    use geo_kernel::Value;

    let mut document = Workbench::from_script("P = Point(xAxis)").unwrap();
    document.run_line("SetCoords(P, 1/0, 0)").unwrap();
    let restored = Workbench::from_script(&document.snapshot_text()).unwrap();
    let c = restored.construction();
    assert_eq!(
        c.value(c.id("P").unwrap()),
        Value::Point {
            x: f64::INFINITY,
            y: 0.0,
        }
    );
}

/// Statistics of separate points, numbers and freehand functions.
#[test]
fn wrapped_statistics_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("statwrap-"));
    assert_eq!(cases.len(), 11);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// `Type` of every conic type, of a conic that changes and of edits.
#[test]
fn conic_types_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("conictype-"));
    assert_eq!(cases.len(), 7);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// Functions that calculus commands made, used wherever a function works.
/// The cases must agree in full: none is listed in `known-gaps.toml`.
#[test]
fn applied_calculus_matches_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("appliedcalculus-"));
    assert_eq!(cases.len(), 79);
    let gaps = gaps::load().unwrap_or_else(|e| panic!("{e}"));
    let listed: Vec<&String> = gaps
        .keys()
        .filter(|id| id.starts_with("appliedcalculus-"))
        .collect();
    assert!(listed.is_empty(), "listed as gaps: {listed:?}");
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(
        report.failures.is_empty(),
        "{}\n{}",
        report.summary(),
        report.failures.join("\n")
    );
}

#[test]
fn transformed_list_curves_write_the_reference_text() {
    let cases = selected_cases(|case| {
        case.id.starts_with("listcurvetext-") || case.id.starts_with("listcurvespline-")
    });
    assert_eq!(cases.len(), 5);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn partial_calculus_matches_reference_values() {
    let cases = selected_cases(|case| case.id.starts_with("partialcalculus-"));
    assert_eq!(cases.len(), 4);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn called_conditions_and_derivative_text_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("calculusbounds-"));
    assert_eq!(cases.len(), 4);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn nested_optimizers_cascade_during_each_trial() {
    let cases = selected_cases(|case| {
        case.id == "sampledcommands-optimizers-001"
            || case.id.starts_with("openforms-nestedoptimum-")
            || case.id == "optimizerreview-mixedmover-002"
    });
    assert_eq!(cases.len(), 5);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn object_iterations_and_sampled_distributions_match_geogebra() {
    let cases = selected_cases(|case| {
        matches!(
            case.id.as_str(),
            "sampledcommands-polygon-001"
                | "sampledcommands-function-001"
                | "sampledcommands-distribution-001"
        )
    });
    assert_eq!(cases.len(), 3);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn numerical_objects_match_reference_values() {
    let cases = selected_cases(|case| case.id.starts_with("numericpresent-"));
    assert_eq!(cases.len(), 2);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn sampled_distributions_match_the_reference_cache() {
    let cases = selected_cases(|case| case.id.starts_with("functiondistribution-"));
    assert_eq!(cases.len(), 2);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn transformed_and_implicit_paths_match_geogebra() {
    let cases = selected_cases(|case| {
        matches!(
            case.group.as_str(),
            "implicitparameters" | "transformedpaths"
        )
    });
    assert_eq!(cases.len(), 5);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn late_output_slots_match_geogebra() {
    let cases: Vec<_> = CASES
        .iter()
        .filter(|case| case.group == "lateoutputs")
        .cloned()
        .collect();
    assert_eq!(cases.len(), 122);
    let result = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(result.failures.is_empty(), "{}", result.failures.join("\n"));
}

#[test]
fn kernel_agrees_with_golden_data() {
    if std::env::var_os("GEO_GOLDEN_REQUIRE_GIAC").is_some() {
        require_giac();
    }
    let mut cases = CASES.to_vec();
    let gaps = gaps::load().unwrap_or_else(|e| panic!("{e}"));
    apply_desktop_expectations(&mut cases);
    apply_prover_condition_order(&mut cases);
    let r = report::evaluate(&cases, &gaps);
    println!("{}", r.summary());
    assert!(
        r.harness_cases.cmp(&MIN_GOLDEN_CASES).is_ge(),
        "only {} ggb-harness cases, expected at least {MIN_GOLDEN_CASES}",
        r.harness_cases
    );
    assert!(
        r.failures.is_empty(),
        "{}\n{}",
        r.summary(),
        r.failures.join("\n")
    );
}

fn apply_prover_condition_order(cases: &mut [model::Case]) {
    use model::ExpectedData::{List, Text};

    // The prover numbers these two segments in identity-hash order. Both
    // sides have been observed first in recordings of this same equality.
    for id in ["prove-expression-019", "prove-expression-021"] {
        let List(details) = desktop_snapshot(cases, id, 0, "q") else {
            panic!("{id} no longer records proof details");
        };
        let Some(List(conditions)) = &mut details[1].data else {
            panic!("{id} no longer records proof conditions");
        };
        let Some(Text(condition)) = &mut conditions[0].data else {
            panic!("{id} no longer records a segment equality");
        };
        assert!(matches!(condition.as_str(), "s = t" | "t = s"));
        if condition == "t = s" {
            *condition = "s = t".into();
        }
    }

    // The segments of a longer formula are numbered the same way, so the
    // sides, terms and factors of its conditions change places from one
    // construction to the next. The kernel's order is fixed.
    fn unordered(condition: &str) -> Vec<Vec<Vec<&str>>> {
        let mut sides: Vec<Vec<Vec<&str>>> = condition
            .split(" = ")
            .map(|side| {
                let mut terms: Vec<Vec<&str>> = side
                    .split(" + ")
                    .map(|term| {
                        let mut factors: Vec<&str> = term.split(' ').collect();
                        factors.sort_unstable();
                        factors
                    })
                    .collect();
                terms.sort_unstable();
                terms
            })
            .collect();
        sides.sort_unstable();
        sides
    }
    let formulas: [(&str, &[&str]); 10] = [
        (
            "prove-longformula-001",
            &[
                "s = v + u + t",
                "u + s = v + t",
                "u + t + s = v",
                "v + s = u + t",
                "v + t + s = u",
                "v + u + s = t",
            ],
        ),
        (
            "prove-longformula-003",
            &[
                "s = v + u + t",
                "t + s = v + u",
                "u + s = v + t",
                "v + s = u + t",
                "v + t + s = u",
                "v + u + s = t",
            ],
        ),
        (
            "prove-longformula-009",
            &["s t = w j + u v", "w j + s t = u v"],
        ),
        (
            "prove-longformula-014",
            &["s² t * 2 + s t² + s³ = s t u * 2 + t² u + s² u"],
        ),
        ("prove-unreadable-003", &["s = u * 2"]),
        ("prove-unreadable-012", &["s² = s u"]),
        ("prove-threelengths-001", &["s = u + t", "t + s = u"]),
        (
            "prove-threelengths-002",
            &["t + s * 3 = u", "u + s * 3 = t"],
        ),
        (
            "prove-threelengths-003",
            &["t + s * 3 = u", "u + s * 3 = t"],
        ),
        (
            "prove-threelengths-004",
            &["s = u * 3 + t", "u * 3 + s = t"],
        ),
    ];
    for (id, texts) in formulas {
        let List(details) = desktop_snapshot(cases, id, 0, "q") else {
            panic!("{id} no longer records proof details");
        };
        let Some(List(conditions)) = &mut details[1].data else {
            panic!("{id} no longer records proof conditions");
        };
        let mut recorded = Vec::new();
        for (condition, text) in conditions.iter_mut().zip(texts) {
            let Some(Text(condition)) = &mut condition.data else {
                panic!("{id} no longer records conditions of a formula");
            };
            recorded.push(std::mem::replace(condition, (*text).into()));
        }
        assert_eq!(conditions.len(), texts.len(), "{id}");
        let mut recorded: Vec<_> = recorded.iter().map(|text| unordered(text)).collect();
        let mut expected: Vec<_> = texts.iter().map(|text| unordered(text)).collect();
        recorded.sort_unstable();
        expected.sort_unstable();
        assert_eq!(recorded, expected, "{id}");
    }
}

#[cfg(not(feature = "giac"))]
fn require_giac() {
    panic!("the Giac golden profile requires the geo-golden giac feature");
}

#[cfg(feature = "giac")]
fn require_giac() {
    assert!(
        geo_kernel::giac_backend_active(),
        "the Giac golden profile requires geo-kernel/giac and a working Giac library"
    );

    // PlotSolve has no kernel-only implementation.
    let c = script::load("f(x) = x - 2\nresult = PlotSolve(f)").expect("run the Giac kernel probe");
    let points = c
        .elements(c.id("result").unwrap())
        .expect("Giac must return the probe's list of points");
    let points: Vec<_> = points.iter().collect();
    assert!(
        matches!(
            points.as_slice(),
            [geo_kernel::expr::Element::Value(
                Kind::Point,
                Value::Point { x: 2.0, y: 0.0 }
            )]
        ),
        "the Giac kernel probe must return [(2, 0)], got {points:?}"
    );
}

/// Apply only the recorded variant at each listed snapshot position. The
/// normal comparator still checks every element, coordinate, and object.
fn apply_desktop_expectations(cases: &mut [model::Case]) {
    use model::ExpectedData::{List, Number, Point};

    let intel_mac = cfg!(all(target_os = "macos", target_arch = "x86_64"));
    let windows = cfg!(all(target_os = "windows", target_arch = "x86_64"));
    // The rebuilt arm64 Giac gives the Intel macOS transcript byte for byte.
    let arm64_mac = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    if intel_mac {
        let point = desktop_snapshot(cases, "misc-maximizepoint-015", 0, "M");
        assert!(matches!(point, Point { .. }));
        // This is the optimizer's Intel result with either backend.
        *point = Point {
            x: 4.000000050592005,
            y: 3.9999999494079943,
        };
    }
    if !(intel_mac || arm64_mac || windows) || !geo_kernel::giac_backend_active() {
        return;
    }

    type Order = (String, usize, String, Vec<usize>);
    let orders: Vec<Order> = serde_json::from_str(include_str!("../desktop-giac-orders.json"))
        .expect("recorded desktop Giac result orders");
    for (id, step, label, order) in orders {
        let List(elements) = desktop_snapshot(cases, &id, step, &label) else {
            panic!("{id} {step}:{label} no longer records a list");
        };
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert!(
            sorted.into_iter().eq(0..elements.len()),
            "{id} {step}:{label} has an invalid result permutation"
        );
        *elements = order
            .into_iter()
            .map(|index| elements[index].clone())
            .collect();
    }

    if windows {
        let List(elements) = desktop_snapshot(cases, "cas-edge-004", 0, "r2") else {
            panic!("cas-edge-004 0:r2 no longer records a list");
        };
        assert_eq!(elements.len(), 1);
        let Some(Number(value)) = &mut elements[0].data else {
            panic!("cas-edge-004 0:r2 no longer records a numeric solution");
        };
        *value = -8.881784197001E-6;
    }
}

fn desktop_snapshot<'a>(
    cases: &'a mut [model::Case],
    id: &str,
    step: usize,
    label: &str,
) -> &'a mut model::ExpectedData {
    cases
        .iter_mut()
        .find(|case| case.id == id)
        .and_then(|case| case.snapshots.get_mut(step))
        .and_then(|snapshot| snapshot.get_mut(label))
        .and_then(|object| object.data.as_mut())
        .unwrap_or_else(|| {
            panic!("desktop allow-list refers to missing object {id} {step}:{label}")
        })
}

#[test]
fn reduced_row_echelon_form_preserves_the_reference_zero_sign() {
    let cases = &*CASES;
    let case = cases
        .iter()
        .find(|c| c.id == "matrixdilate-elimination-011")
        .unwrap();
    let Some(model::ExpectedData::List(rows)) = &case.snapshots[0]["a"].data else {
        panic!("expected a matrix snapshot");
    };
    let Some(model::ExpectedData::List(row)) = &rows[0].data else {
        panic!("expected a matrix row");
    };
    let Some(model::ExpectedData::Number(want)) = row[1].data else {
        panic!("expected a number");
    };
    let c = script::load(&case.script.join("\n")).unwrap();
    let matrix = c.elements(c.id("a").unwrap()).unwrap();
    let Some(geo_kernel::expr::Element::List(row)) = matrix.get(0) else {
        panic!("expected a matrix row");
    };
    let Some(geo_kernel::expr::Element::Value(Kind::Number, Value::Number(actual))) = row.get(1)
    else {
        panic!("expected a number");
    };
    assert_eq!(actual.to_bits(), want.to_bits());
}

#[test]
fn axes_are_fixed_before_and_after_editing_a_construction() {
    let mut c = Construction::new();
    let start = c.checkpoint();
    let x = c.id("xAxis").unwrap();
    let y = c.id("yAxis").unwrap();
    assert!(c.is_empty());
    for id in [x, y] {
        assert_eq!(c.kind(id), Kind::Line);
        assert!(!c.def(id).is_free());
        assert!(!c.is_movable(id));
        assert_eq!(
            c.move_point(id, 3.0, 4.0),
            Err(Error::NotFree(c.label(id).to_string()))
        );
    }
    assert!(c.id("XAxis").is_none());
    assert!(c.add("xAxis", Def::Number(1.0)).is_err());
    assert!(c.add("copy", c.def(y)).is_err());
    script::exec(&mut c, "P = Intersect(xAxis, yAxis)").unwrap();
    c.rollback(start).unwrap();
    assert_eq!(c.id("xAxis"), Some(x));
    assert_eq!(c.id("yAxis"), Some(y));
    assert!(c.is_empty());

    let mut w = geo_app_core::workbench::Workbench::default();
    w.run_line("P = Intersect(xAxis, yAxis)").unwrap();
    assert!(!w.delete(w.construction().id("xAxis").unwrap()));
    assert!(w.construction().id("P").is_some());
    assert!(w.delete(w.construction().id("P").unwrap()));
    assert!(w.construction().id("xAxis").is_some());
    assert!(w.undo());
    assert!(w.construction().id("P").is_some());
}

#[test]
fn a_ragged_coefficient_matrix_creates_no_conic() {
    let mut c = script::load("l = {{1,0,0},{0,1},{0,0,-4}}").unwrap();
    for input in ["k = Conic(l)", "k = Conic({{1,0,0},{0,1},{0,0,-4}})"] {
        let err = script::exec(&mut c, input).unwrap_err();
        assert!(err.contains("matrix row"), "{input}: {err}");
        assert!(c.id("k").is_none());
        assert_eq!(c.len(), 1);
    }
}

#[test]
fn interval_commands_still_reject_invalid_arguments() {
    let mut c = script::load("a = 1\nb = 3\nA = (0, 0)").unwrap();
    for cmd in ["Center", "Midpoint"] {
        for arg in ["x > a, x < b", "x = 3", "Midpoint(A, A) < x"] {
            assert!(script::exec(&mut c, &format!("m = {cmd}({arg})")).is_err());
            assert!(c.id("m").is_none());
        }
    }
}

#[test]
fn a_bound_that_reads_x_gives_an_undefined_number() {
    let c = script::load("m = Center(x < x + 1)\nn = Center(x < 2x)").unwrap();
    for label in ["m", "n"] {
        let id = c.id(label).unwrap();
        assert_eq!(c.kind(id), Kind::Number);
        assert_eq!(c.value(id), Value::Undefined);
    }
}

#[test]
fn trilinear_rejects_an_axis_before_packing_its_id() {
    let mut c = script::load("A = (0, 0)\nB = (1, 0)\nC = (0, 1)\na = 1").unwrap();
    for (line, expected) in [
        (
            "P = Trilinear(xAxis, B, C, a, a, a)",
            "`xAxis` is a line, expected a point",
        ),
        (
            "P = Trilinear(A, B, C, a, yAxis, a)",
            "`yAxis` is a line, expected a number or angle",
        ),
    ] {
        assert_eq!(script::exec(&mut c, line).unwrap_err(), expected);
        assert!(c.id("P").is_none());
    }
}

#[test]
fn fitted_svg_view_contains_bounded_conics() {
    for (coefficients, radius) in [
        ("1, 1, 0, 0, 0, 0", 0.0),
        ("1, 1, -4, 0, 0, 0", 2.0),
        // Half-axes 5 and 3 at 45 degrees.
        ("17, 17, -225, -16, 0, 0", 17.0_f64.sqrt()),
    ] {
        let c = script::load(&format!("A = (30, 30)\nk = Conic({coefficients})")).unwrap();
        let view = geo_kernel::svg::View::fit(&c);
        assert!(view.xmin <= -radius && view.ymin <= -radius, "{view:?}");
        assert!(view.xmax >= 30.0 && view.ymax >= 30.0, "{view:?}");
    }
}

#[test]
fn a_rolled_back_addition_restores_take_slots() {
    let cases = &*CASES;
    let case = cases
        .iter()
        .find(|c| c.id == "keptvalues-checkpoint-002")
        .unwrap();
    let mut c = script::load(&case.script[..3].join("\n")).unwrap();
    let n = c.id("n").unwrap();
    assert_eq!(c.value(n), Value::Number(0.0));
    let checkpoint = c.checkpoint();
    script::exec(&mut c, &case.script[3]).unwrap();
    assert_eq!(c.value(n), Value::Number(2.0));
    c.rollback(checkpoint).unwrap();
    assert_eq!(c.value(n), Value::Number(0.0));
}

/// The minimal constructions of the causes the real-file comparison found
/// (`tools/ggb-harness/cases/make_realfiles.py`). None is a known gap.
#[test]
fn real_file_causes_match_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("realfiles-"));
    assert!(!cases.is_empty());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(
        report.failures.is_empty(),
        "{}\n{}",
        report.summary(),
        report.failures.join("\n")
    );
}

/// Kernel parity 7: `l(n)` of conics and lines, free `t` in folds,
/// `Extremum` through `ExtremumFinder`, exact `nCr` and `nPr`, iterations
/// of objects. The cases must agree in full.
#[test]
fn kernel_parity_seven_matches_geogebra() {
    let cases = selected_cases(|case| case.id.starts_with("kernelparityseven-"));
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(
        report.failures.is_empty(),
        "{}\n{}",
        report.summary(),
        report.failures.join("\n")
    );
}

#[test]
fn list_selections_match_geogebra() {
    let cases = selected_cases(|case| {
        case.id.starts_with("listconics-") || case.id.starts_with("listselection-")
    });
    assert_eq!(cases.len(), 6);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(
        report.failures.is_empty(),
        "{}\n{}",
        report.summary(),
        report.failures.join("\n")
    );
}
