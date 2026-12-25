//! Every golden script, saved and opened again.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// The objects that are lost, one sorted line per script: `<case>: <labels>`.
const LOSSES: &str = include_str!("reopen_losses.txt");

/// What the document of `script` loses when it is saved and opened again, and
/// the first reason. `None` for a script that the port does not run.
fn losses(name: &str, script: &str) -> Option<(String, String)> {
    let wb = Workbench::from_script(script).ok()?;
    let bytes = match wb.export_ggb(None) {
        Ok(bytes) => bytes,
        Err(why) => return Some(("(not saved)".into(), why.to_string())),
    };
    let mut again = Workbench::default();
    if again.load_bytes(&bytes, name).is_err() {
        let why = geo_import::import(&bytes).err().map(|e| e.to_string());
        return Some(("(not opened)".into(), why.unwrap_or_default()));
    }
    let (before, after) = (wb.construction(), again.construction());
    let (old, new) = (labelled(before), labelled(after));
    let mut lost: Vec<String> = Vec::new();
    for (label, &id) in &old {
        match new.get(label).map(|&id| after.kind(id)) {
            None => lost.push((*label).into()),
            Some(kind) if kind != before.kind(id) => {
                lost.push(format!("{label} ({} -> {kind})", before.kind(id)))
            }
            Some(_) => {}
        }
    }
    lost.extend(
        new.keys()
            .filter(|label| !old.contains_key(*label))
            .map(|label| format!("+{label}")),
    );
    let skipped = geo_import::import(&bytes).ok()?.skipped;
    let why = skipped
        .first()
        .map(|s| format!("{}: {}", s.label, s.reason));
    Some((lost.join(" "), why.unwrap_or_default()))
}

/// A loss that is not listed fails, and so does a listed one that is cured.
#[test]
fn golden_scripts_keep_their_objects_when_saved_and_opened_again() {
    let cases = load_all(&repo_root()).unwrap();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(BTreeMap::new());
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(6));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let run = || losses(&case.id, &case.script.join("\n"));
                    let lost = if case.id.contains("-nocas-") {
                        geo_kernel::expr::without_cas(run)
                    } else {
                        run()
                    };
                    if let Some((lost, why)) = lost.filter(|(lost, _)| !lost.is_empty()) {
                        let line = format!("{}: {lost}", case.id);
                        found.lock().unwrap().insert(line, why);
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let listed: BTreeSet<&str> = LOSSES.lines().collect();
    let mut difference: Vec<String> = found
        .iter()
        .filter(|(line, _)| !listed.contains(line.as_str()))
        .map(|(line, why)| format!("+ {line}\n  {}", why.escape_debug()))
        .collect();
    let cured = listed.iter().filter(|line| !found.contains_key(**line));
    difference.extend(cured.map(|line| format!("- {line}")));
    assert!(difference.is_empty(), "{}", difference.join("\n"));
    assert!(LOSSES.lines().is_sorted());
}
