//! The `ggbscripts` group: the click and update scripts of objects, the
//! scripting commands as a script runs them, and what an error leaves behind.
//! The `scriptstyles` group: the commands that change how objects look.
//! The `scriptviews` group: the commands that change the view.
//! The `turtle` group: the turtle, its commands, playback and reload.
//! The `buttons` group: buttons of a construction line and their scripts.

use geo_golden::{gaps, model, repo_root, report};

#[test]
fn ggbscripts_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("ggbscripts-"));
    assert_eq!(cases.len(), 10);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn scriptstyles_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptstyles-"));
    assert_eq!(cases.len(), 12);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn scriptviews_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptviews-"));
    assert_eq!(cases.len(), 8);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn scriptobjects_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptobjects-"));
    assert_eq!(cases.len(), 8);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn scriptevents_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptevents-"));
    assert_eq!(cases.len(), 10);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn turtle_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("turtle-"));
    assert_eq!(cases.len(), 53);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn buttons_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("buttons-"));
    assert_eq!(cases.len(), 9);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn scriptdata_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptdata-"));
    assert_eq!(cases.len(), 29);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}
