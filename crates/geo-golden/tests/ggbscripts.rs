//! The `ggbscripts` group: the click and update scripts of objects, the
//! scripting commands as a script runs them, and what an error leaves behind.
//! The `scriptstyles` group: the commands that change how objects look.
//! The `scriptviews` group: the commands that change the view.
//! The `turtle` group: the turtle, its commands, playback and reload.
//! The `buttons` group: buttons of a construction line and their scripts.
//! The `listindex` group: the selected element of a list.
//! The `attachview` group: copies attached to a view.
//! The `randomslider` group: random sliders that take new values.
//! The `setimage` group: the command that fills an object with a picture.

use geo_golden::{gaps, model, repo_root, report};

#[test]
fn seeded_script_replay_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.group == "seededreplay");
    assert_eq!(cases.len(), 4);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn dynamic_table_colors_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("tablecolor-"));
    assert_eq!(cases.len(), 1);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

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
fn scriptparity_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptparity-"));
    assert!(!cases.is_empty());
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
fn script_fixed_flags_and_angle_sliders_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases
        .retain(|case| case.id.starts_with("scriptfixed-") || case.id.starts_with("scriptangles-"));
    assert_eq!(cases.len(), 3);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn scriptevents_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptevents-"));
    assert_eq!(cases.len(), 91);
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

#[test]
fn setimage_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("setimage-"));
    assert_eq!(cases.len(), 6);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn listindex_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("listindex-"));
    assert_eq!(cases.len(), 5);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn script_copies_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptcopies-"));
    assert_eq!(cases.len(), 6);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn attachview_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("attachview-"));
    assert_eq!(cases.len(), 7);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn randomslider_matches_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("randomslider-"));
    assert_eq!(cases.len(), 2);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

/// The `run` steps typed into the input bar: the reference records them
/// through the entry of its input bar, so the typed scripting commands must
/// give the same documents as the script lines do.
#[test]
fn typed_scripting_commands_match_geogebra() {
    const GROUPS: [&str; 20] = [
        "ggbscripts-",
        "scriptstyles-",
        "scriptviews-",
        "scriptobjects-",
        "scriptevents-",
        "scriptdata-",
        "turtle-",
        "buttons-",
        "setimage-",
        "attachview-",
        "randomslider-",
        "scriptcommands-",
        "scriptfixed-",
        "scriptangles-",
        "scriptobjectchanges-",
        "scriptcopies-",
        "lateoutputs-late",
        "lateoutputs-waiting",
        "waitinggroups-",
        "funcrest-splinefault-",
    ];
    // The generator drops an undo point with the XML of the one before it,
    // here the one of `TurtleLeft`. The input bar of Desktop keeps it, as
    // `typed-turtle` of the clipboard recording shows.
    const SAME_XML: [&str; 1] = ["turtle-undo-001"];
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| {
        GROUPS.iter().any(|group| case.id.starts_with(group))
            && !SAME_XML.contains(&case.id.as_str())
            && case
                .steps
                .iter()
                .any(|step| matches!(step, model::Step::Run { .. }))
    });
    assert!(cases.len() >= 40, "{} cases", cases.len());
    let failures: Vec<String> = cases
        .iter()
        .flat_map(|case| {
            geo_golden::replay::replay_typed(case)
                .mismatches
                .into_iter()
                .map(move |m| {
                    format!(
                        "{} step {}: {} {:?} != {:?}",
                        case.id, m.step, m.label, m.expected, m.actual
                    )
                })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn scriptcommands_match_geogebra() {
    let mut cases = model::load_all(&repo_root()).unwrap();
    cases.retain(|case| case.id.starts_with("scriptcommands-"));
    assert_eq!(cases.len(), 9);
    let report = report::evaluate(&cases, &gaps::Gaps::new());
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}
