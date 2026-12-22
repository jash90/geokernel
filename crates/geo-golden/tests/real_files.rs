//! Real user files against the reference.
//!
//! `tools/ggb-harness/harness.sh real-files` opens every `.ggb` of a corpus
//! directory in the pinned reference and records, per file, its objects, the
//! XML it saves back and the states after slider and click-script steps. This
//! test opens the same files through the import and the kernel, replays the
//! steps and compares field by field. It does nothing unless
//! `GEOKERNEL_REAL_CORPUS` names the corpus directory (with its `recordings`
//! subdirectory); then it must find recordings and source files for all of
//! them. Differences are reported, not failed: one line per file and a summary
//! grouped by cause, on stdout and in `recordings/report.txt`.
//! `GEOKERNEL_REAL_FILTER` keeps the files whose path contains it, and
//! `GEOKERNEL_REAL_VERBOSE` lists every difference under its file.

use geo_app_core::describe::{degrees, object_text};
use geo_app_core::workbench::Workbench;
use geo_golden::compare::compare_construction_object;
use geo_golden::model::expected_from_json_in;
use geo_kernel::{Construction, Id, Kind, Value as KernelValue};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

/// Saved tags whose attributes are compared, object by object, between the
/// reference's saved XML and the export of the imported document.
const STYLE_TAGS: &[&str] = &[
    "show",
    "objColor",
    "layer",
    "labelMode",
    "caption",
    "condition",
    "lineStyle",
    "pointSize",
    "pointStyle",
    "decoration",
    "fixed",
    "slider",
    "animation",
];

struct Difference {
    label: String,
    /// 0 for the opened file, then the step after which it shows.
    state: usize,
    /// Groups the differences in the summary.
    cause: String,
    detail: String,
}

enum Outcome {
    Compared {
        agreed: usize,
        total: usize,
        differences: Vec<Difference>,
    },
    ReferenceFailed(String),
    OtherViews,
    NotOpened(String),
    Panicked(String),
}

fn labelled(c: &Construction) -> BTreeMap<&str, Id> {
    c.ids()
        .filter_map(|id| {
            let label = c.label(id);
            (!label.starts_with('\0')).then_some((label, id))
        })
        .collect()
}

fn recordings(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            recordings(&path, out);
        } else if path.to_string_lossy().ends_with(".ggb.json") {
            out.push(path);
        }
    }
}

/// The attributes of each top-level tag of a saved element, first occurrence.
/// The XML of a dependent object starts with its command or expression tag.
fn element_tags(xml: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut tags = BTreeMap::new();
    let Some(open) = xml.find("<element ") else {
        return tags;
    };
    let mut rest = &xml[open..];
    // Skip the opening `<element ...>` tag.
    if let Some(end) = rest.find('>') {
        rest = &rest[end + 1..];
    }
    let mut depth = 0usize;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if tag.starts_with('/') {
            if depth == 0 {
                break;
            }
            depth -= 1;
            continue;
        }
        let self_closing = tag.ends_with('/');
        let body = tag.trim_end_matches('/');
        let name = body.split_whitespace().next().unwrap_or("").to_owned();
        if depth == 0 && !tags.contains_key(&name) {
            tags.insert(name, attributes(body));
        }
        if !self_closing {
            depth += 1;
        }
    }
    tags
}

/// Whether two saved attribute values mean the same: equal text, or numbers
/// within the float precision some attributes are kept in.
fn same_attribute(a: &str, b: &str) -> bool {
    a == b
        || match (a.parse::<f64>(), b.parse::<f64>()) {
            (Ok(x), Ok(y)) => (x - y).abs() <= 1e-6 * x.abs().max(y.abs()).max(1.0),
            _ => false,
        }
}

fn attributes(tag: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut rest = tag.split_once(char::is_whitespace).map_or("", |(_, r)| r);
    while let Some(eq) = rest.find("=\"") {
        let key = rest[..eq].trim().to_owned();
        let after = &rest[eq + 2..];
        let Some(close) = after.find('"') else { break };
        out.insert(key, unescape(&after[..close]));
        rest = &after[close + 1..];
    }
    out
}

fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#10;", "\n")
        .replace("&amp;", "&")
}

/// The saved `<element>` blocks of a document's construction, by label.
fn saved_elements(xml: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<element ") {
        rest = &rest[start..];
        let Some(end) = rest.find("</element>") else {
            break;
        };
        let block = &rest[..end + "</element>".len()];
        let open = &block[..block.find('>').unwrap_or(block.len())];
        if let Some(label) = attributes(open).remove("label") {
            out.entry(label).or_insert_with(|| block.to_owned());
        }
        rest = &rest[end..];
    }
    out
}

/// A reason without the object names in backticks, so that the same cause
/// in other files groups together.
fn without_names(reason: &str) -> String {
    let mut out = String::new();
    for (i, part) in reason.split('`').enumerate() {
        out.push_str(if i % 2 == 1 { "…" } else { part });
    }
    out
}

/// The command name of a definition, or the class of an object without one.
fn command_of(definition: &str, class: &str) -> String {
    match definition.find('[').or_else(|| definition.find('(')) {
        Some(at) if at > 0 && definition[..at].chars().all(char::is_alphanumeric) => {
            definition[..at].to_owned()
        }
        _ if definition.is_empty() => format!("free {class}"),
        _ => format!("expression {class}"),
    }
}

/// Whether `id` can be drawn: `GeoElement.isEuclidianVisible`, which the
/// recordings hold, also asks `showInEuclidianView`, false for an undefined
/// object in most classes, a point at infinity (`z = 0`) and a vector
/// with an infinite coordinate. GeoImplicitCurve always passes this check.
fn drawn(c: &Construction, id: Id) -> bool {
    if c.kind(id) == Kind::ImplicitCurve {
        return true;
    }
    match c.value(id) {
        KernelValue::Vector { x, y } => x.is_finite() && y.is_finite(),
        KernelValue::HomogeneousPoint { z, .. } => z != 0.0,
        value => value.is_defined(),
    }
}

fn caption(wb: &Workbench, id: Id) -> std::borrow::Cow<'_, str> {
    let c = wb.construction();
    let raw = c
        .appearance(id)
        .caption
        .as_deref()
        .or_else(|| c.control(id).map(|control| control.caption.as_str()))
        .or_else(|| {
            wb.saved_style(c.label(id))
                .map(|style| style.caption.as_str())
        })
        .unwrap_or_default();
    c.expand_caption(id, raw)
}

#[test]
fn caption_comparison_reads_the_value_after_the_click() {
    let mut wb = Workbench::default();
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="button" label="b">
            <caption val="Play"/><ggbscript val="SetCaption[b, &quot;Pause&quot;]"/>
        </element>
    </construction></geogebra>"#;
    wb.load_bytes(xml.as_bytes(), "caption.ggb").unwrap();
    wb.set_scripts_allowed(true);
    let id = wb.construction().id("b").unwrap();
    assert_eq!(caption(&wb, id), "Play");
    wb.click("b", None).unwrap();
    assert_eq!(caption(&wb, id), "Pause");
}

fn compare_file(corpus: &Path, recording: &Value) -> Outcome {
    match recording["status"].as_str() {
        Some("failed") => {
            return Outcome::ReferenceFailed(recording["error"].as_str().unwrap_or("").into())
        }
        Some("3d-cas") => return Outcome::OtherViews,
        _ => {}
    }
    let file = recording["file"].as_str().expect("recording without file");
    let source = corpus.join(file);
    let bytes = fs::read(&source)
        .unwrap_or_else(|e| panic!("{}: source file missing: {e}", source.display()));
    let imported = match geo_import::import_for_replay(&bytes) {
        Ok(imported) => imported,
        Err(e) => return Outcome::NotOpened(format!("import: {e}")),
    };
    let skipped: BTreeMap<&str, String> = imported
        .skipped
        .iter()
        .map(|s| {
            (
                s.label.as_str(),
                format!("skipped {}: {}", s.kind, without_names(&s.reason)),
            )
        })
        .collect();
    let mut wb = Workbench::default();
    // RealFiles.java seeds the application before reading each archive.
    wb.set_random_seed(1);
    if let Err(e) = wb.load_bytes(&bytes, file) {
        return Outcome::NotOpened(e);
    }
    wb.set_scripts_allowed(true);

    let objects = recording["objects"].as_object().unwrap();
    let mut differences = Vec::new();
    let mut note = |label: &str, state: usize, cause: String, detail: String| {
        differences.push(Difference {
            label: label.to_owned(),
            state,
            cause,
            detail,
        });
    };
    let command = |label: &str| {
        let Some(object) = objects.get(label) else {
            return "object made by a step".to_owned();
        };
        command_of(
            object["definition"].as_str().unwrap_or(""),
            object["class"].as_str().unwrap_or("?"),
        )
    };

    // The presentation the reference saves back against the export of the import.
    match wb.export_ggb(wb.file_view()) {
        Ok(exported) => {
            let xml = geo_import::archive::extract_xml(&exported)
                .unwrap()
                .into_owned();
            let ours = saved_elements(&xml);
            for (label, object) in objects {
                let (Some(theirs), Some(mine)) = (object["xml"].as_str(), ours.get(label)) else {
                    continue;
                };
                let (theirs, mine) = (element_tags(theirs), element_tags(mine));
                for &tag in STYLE_TAGS {
                    match (theirs.get(tag), mine.get(tag)) {
                        (None, None) => {}
                        (Some(a), Some(b)) => {
                            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
                            for key in keys {
                                let (x, y) = (a.get(key), b.get(key));
                                let same = match (x, y) {
                                    (Some(x), Some(y)) => same_attribute(x, y),
                                    _ => false,
                                };
                                if !same {
                                    note(
                                        label,
                                        0,
                                        format!("saved <{tag} {key}>"),
                                        format!("reference {x:?}, ours {y:?}"),
                                    );
                                }
                            }
                        }
                        (a, b) => note(
                            label,
                            0,
                            format!(
                                "saved <{tag}> {}",
                                if a.is_none() {
                                    "only ours"
                                } else {
                                    "only reference"
                                }
                            ),
                            format!("reference {a:?}, ours {b:?}"),
                        ),
                    }
                }
            }
        }
        Err(e) => note("", 0, "export failed".into(), e.to_string()),
    }

    // Recordings before the schema field wrote an infinite sample as null.
    let schema = recording["schema"].as_u64().map_or(2, |s| s as u32);
    let states = recording["states"].as_array().unwrap();
    let steps = recording["steps"].as_array().unwrap();
    for (index, state) in states.iter().enumerate() {
        if index > 0 {
            let step = &steps[index - 1];
            let result = if let Some(line) = step["line"].as_str() {
                wb.run_command(line).map(|_| ())
            } else if let Some(label) = step["click"].as_str() {
                wb.click(label, None).map(|_| ())
            } else {
                Ok(())
            };
            if let Err(e) = result {
                note("", index, "step failed".into(), e);
            }
        }
        let _format = geo_app_core::describe::in_format(wb.number_format());
        let c = wb.construction();
        let ours = labelled(c);
        let state = state.as_object().unwrap();
        for (label, fields) in state {
            let Some(&id) = ours.get(label.as_str()) else {
                // Reported once, on the opened file or where it appears.
                if index == 0 || !states[index - 1].as_object().unwrap().contains_key(label) {
                    let cause = skipped
                        .get(label.as_str())
                        .cloned()
                        .unwrap_or_else(|| format!("missing {}", command(label)));
                    note(label, index, cause, String::new());
                }
                continue;
            };
            let value = &fields["value"];
            let special = matches!(
                value["type"].as_str(),
                Some("button" | "textfield" | "image" | "input_box")
            );
            if value.get("error").is_some() {
                // The reference could not describe it; nothing to compare.
            } else if !special {
                match expected_from_json_in(value, schema) {
                    Ok(expected) => {
                        if let Err(why) = compare_construction_object(&expected, c, id) {
                            note(label, index, format!("value of {}", command(label)), why);
                        }
                    }
                    Err(why) => note(label, index, "unreadable recording".into(), why),
                }
            }
            let visible = wb.is_visible(id) && drawn(c, id);
            if fields["visible"].as_bool() != Some(visible) {
                note(
                    label,
                    index,
                    "visibility".into(),
                    format!("reference {}, ours {visible}", fields["visible"]),
                );
            }
            // The text of the algebra view's value, for a defined object (an
            // undefined one shows the localised word in both), and not for a
            // function, whose row shows its formula.
            let shown_text = match (c.kind(id), c.value(id)) {
                (Kind::Angle, KernelValue::Number(n)) => degrees(n),
                _ => object_text(c, id),
            };
            if let (Some(expected), Some(true)) =
                (fields["value_string"].as_str(), fields["defined"].as_bool())
            {
                let actual = shown_text;
                if actual != expected && !actual.is_empty() {
                    note(
                        label,
                        index,
                        format!("value text of {}", command(label)),
                        format!("reference {expected:?}, ours {actual:?}"),
                    );
                }
            }
            if let Some(expected) = fields["caption"].as_str() {
                let actual = caption(&wb, id);
                if actual != expected {
                    note(
                        label,
                        index,
                        "drawn caption".into(),
                        format!("reference {expected:?}, ours {actual:?}"),
                    );
                }
            }
        }
        if index == 0 {
            for label in ours.keys() {
                if !state.contains_key(*label) {
                    note(label, 0, "extra object".into(), String::new());
                }
            }
        }
    }
    let total = objects.len();
    let broken: BTreeSet<&str> = differences
        .iter()
        .filter(|d| objects.contains_key(&d.label))
        .map(|d| d.label.as_str())
        .collect();
    Outcome::Compared {
        agreed: total - broken.len(),
        total,
        differences,
    }
}

#[test]
fn real_files_agree_with_the_reference() {
    let Some(corpus) = std::env::var_os("GEOKERNEL_REAL_CORPUS").map(PathBuf::from) else {
        return;
    };
    let filter = std::env::var("GEOKERNEL_REAL_FILTER").unwrap_or_default();
    // Every difference under its file, not only the first three.
    let verbose = std::env::var_os("GEOKERNEL_REAL_VERBOSE").is_some();
    let dir = corpus.join("recordings");
    assert!(dir.is_dir(), "{}: no recordings", dir.display());
    let mut paths = Vec::new();
    recordings(&dir, &mut paths);
    paths.retain(|p| p.to_string_lossy().contains(&filter));
    assert!(!paths.is_empty(), "{}: no recordings", dir.display());

    let mut report = String::new();
    // Cause -> objects (file, label) it breaks.
    let mut causes: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    let mut examples: BTreeMap<String, String> = BTreeMap::new();
    let (mut agreed_all, mut total_all) = (0, 0);
    let mut unopened = Vec::new();
    for path in &paths {
        let recording: Value = serde_json::from_slice(&fs::read(path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let file = recording["file"].as_str().unwrap_or("?").to_owned();
        let outcome = catch_unwind(AssertUnwindSafe(|| compare_file(&corpus, &recording)))
            .unwrap_or_else(|panic| {
                let message = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                    .unwrap_or_default();
                Outcome::Panicked(message)
            });
        match outcome {
            Outcome::Compared {
                agreed,
                total,
                differences,
            } => {
                agreed_all += agreed;
                total_all += total;
                let mut first = String::new();
                for d in differences.iter().take(3) {
                    let _ = write!(
                        first,
                        "; {} [{}] {}: {}",
                        d.label, d.state, d.cause, d.detail
                    );
                }
                let _ = writeln!(report, "{file}: {agreed}/{total}{first}");
                if verbose {
                    for d in &differences {
                        let _ = writeln!(
                            report,
                            "    {} [{}] {}: {}",
                            d.label, d.state, d.cause, d.detail
                        );
                    }
                }
                for d in differences {
                    examples.entry(d.cause.clone()).or_insert_with(|| {
                        format!("{file} {} [{}]: {}", d.label, d.state, d.detail)
                    });
                    causes
                        .entry(d.cause)
                        .or_default()
                        .insert((file.clone(), d.label));
                }
            }
            Outcome::ReferenceFailed(why) => {
                let _ = writeln!(report, "{file}: the reference cannot open it ({why})");
            }
            Outcome::OtherViews => {
                let _ = writeln!(report, "{file}: 3D or CAS content only");
            }
            Outcome::NotOpened(why) => {
                let _ = writeln!(report, "{file}: not opened: {why}");
                unopened.push(file);
            }
            Outcome::Panicked(why) => {
                let _ = writeln!(report, "{file}: PANIC {why}");
                unopened.push(file);
            }
        }
    }
    let _ = writeln!(
        report,
        "\ntotal: {agreed_all}/{total_all} objects agree, {} files not opened",
        unopened.len()
    );
    let mut ranked: Vec<_> = causes.into_iter().collect();
    ranked.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let _ = writeln!(report, "\nby cause (objects, files):");
    for (cause, objects) in &ranked {
        let files: BTreeSet<_> = objects.iter().map(|(f, _)| f).collect();
        let _ = writeln!(
            report,
            "{:5} {:3}  {cause}  e.g. {}",
            objects.len(),
            files.len(),
            examples[cause]
        );
    }
    print!("{report}");
    let name = if filter.is_empty() {
        "report.txt".to_owned()
    } else {
        format!("report-{}.txt", filter.replace('/', "_"))
    };
    fs::write(dir.join(name), &report).unwrap();
}
