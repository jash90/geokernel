//! The `kernelparity` group: rows of DIFFERENCES.md fixed against the
//! pinned reference. Every case must agree, without known gaps.

use geo_golden::{gaps, model, repo_root, report};

#[test]
fn kernel_parity_cases_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("kernelparity-"));
    assert!(!cases.is_empty());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// The `kernelparitybis` group: the second round of those rows.
#[test]
fn kernel_parity_bis_cases_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("kernelparitybis-"));
    assert!(!cases.is_empty());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// The `kernelparityter` group: the third round of those rows.
#[test]
fn kernel_parity_ter_cases_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("kernelparityter-"));
    assert!(!cases.is_empty());
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}
