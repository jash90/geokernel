//! The `ggbscripts` group: the click and update scripts of objects, the
//! scripting commands as a script runs them, and what an error leaves behind.

use geo_golden::{gaps, model, repo_root, report};

#[test]
fn ggbscripts_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("ggbscripts-"));
    assert_eq!(cases.len(), 10);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}
