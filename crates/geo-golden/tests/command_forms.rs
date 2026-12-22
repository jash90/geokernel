//! The forms columns of the command matrix are backed by data a test checks:
//!
//! * `tools/command-matrix/forms.csv` lists the 2D forms of exactly the
//!   in-scope commands of `docs/command-matrix.csv`;
//! * every row of `tools/command-matrix/form-evidence.toml` names golden
//!   cases that exist, are not known gaps and call the command in that form,
//!   a row of `DIFFERENCES.md` that names the form (`` `Mod(function,
//!   function)` `` in its first cell) and gives it a disposition, or both;
//! * no case of `known-gaps.toml` may call a form that has an evidence row on
//!   a line its mismatches speak against, except for individual forced gaps
//!   recorded alongside an agreeing case for the form;
//! * `forms_total`, `forms_done` and the `done` status of the matrix agree
//!   with those two files (CI has no upstream checkout, so this is what keeps
//!   the matrix from going stale there).
//!
//! `cargo test -p geo-golden --test command_forms -- --ignored --nocapture`
//! prints, for every form, golden cases that show it: the candidates for
//! new evidence rows.

use geo_golden::forms::{self, CommandForms, Evidence};
use geo_golden::model::{Case, ExpectedData, Step};
use geo_golden::replay::replay;
use geo_golden::table::Table;
use geo_golden::{gaps, model, repo_root};
use geo_kernel::Kind;
use std::collections::{BTreeMap, BTreeSet};

const MATRIX_COLUMNS: [&str; 8] = [
    "command",
    "alias_of",
    "group",
    "priority",
    "status",
    "forms_total",
    "forms_done",
    "notes",
];

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn forms() -> BTreeMap<String, CommandForms> {
    forms::parse_forms(&read("tools/command-matrix/forms.csv")).unwrap_or_else(|e| panic!("{e}"))
}

fn evidence() -> Vec<Evidence> {
    forms::parse_evidence(&read("tools/command-matrix/form-evidence.toml"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn matrix() -> Table {
    let t = Table::parse(&read("docs/command-matrix.csv"), "docs/command-matrix.csv")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(t.header, MATRIX_COLUMNS, "docs/command-matrix.csv header");
    t
}

/// Every name of the matrix (commands and aliases) to the command it means.
fn names(m: &Table) -> BTreeMap<String, String> {
    m.rows
        .iter()
        .map(|r| {
            let target = if r[1].is_empty() { &r[0] } else { &r[1] };
            (r[0].clone(), target.clone())
        })
        .collect()
}

fn harness_cases() -> BTreeMap<String, Case> {
    model::load_all(&repo_root())
        .unwrap_or_else(|e| panic!("golden data:\n{e}"))
        .into_iter()
        .filter(|c| c.generator == "ggb-harness")
        .map(|c| (c.id.clone(), c))
        .collect()
}

fn kinds_of(case: &Case) -> BTreeMap<String, Kind> {
    let mut kinds: BTreeMap<_, _> = case.snapshots[0]
        .iter()
        .map(|(l, e)| (l.clone(), e.kind))
        .collect();
    for step in case.spreadsheet.iter().flatten() {
        kinds.extend(
            step.outputs
                .iter()
                .map(|(label, value)| (label.clone(), value.kind)),
        );
        if let Some((label, rhs)) = step.input.as_deref().and_then(|line| line.split_once('=')) {
            if rhs.trim_start().starts_with("Locus(") {
                kinds.insert(label.trim().to_owned(), Kind::Locus);
            }
        }
    }
    kinds
}

/// A form can occur in the script or in later assignments and rejections.
/// Refusal evidence uses only rejections. Solving evidence needs an
/// assignment because a refusal shows no solving variable.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    All,
    Script,
    Rejected,
}

fn lines_of(e: &Evidence) -> Lines {
    if e.refusal {
        Lines::Rejected
    } else if matches!(
        e.command.as_str(),
        "Solve" | "Solutions" | "NSolve" | "NSolutions"
    ) {
        Lines::Script
    } else {
        Lines::All
    }
}

fn case_lines(case: &Case, which: Lines) -> impl Iterator<Item = &String> {
    case.script
        .iter()
        .filter(move |_| which != Lines::Rejected)
        .chain(case.steps.iter().filter_map(move |step| match step {
            Step::Reject { line, .. } if which != Lines::Script => Some(line),
            Step::Add { line } | Step::Redefine { line } | Step::Append { line }
                if which != Lines::Rejected =>
            {
                Some(line)
            }
            // a script command that a run step executes
            Step::Run { line, .. } if which == Lines::All => Some(line),
            _ => None,
        }))
        .chain(case.spreadsheet.iter().flatten().filter_map(move |step| {
            (which == Lines::All && matches!(step.action, model::SpreadsheetAction::Command))
                .then_some(step.input.as_ref())
                .flatten()
        }))
}

fn case_uses_form(
    case: &Case,
    which: Lines,
    names: &BTreeMap<String, String>,
    command: &str,
    form: &str,
) -> bool {
    let kinds = kinds_of(case);
    case_lines(case, which).any(|line| {
        forms::script_uses_form(std::slice::from_ref(line), &kinds, names, command, form)
    })
}

/// CAS-view forms are classified from the row source. An algebra-input
/// form elsewhere in the matrix keeps using the construction script.
fn cas_row_uses_form(case: &Case, command: &str, form: &str) -> bool {
    let Some(row) = &case.cascell else {
        return false;
    };
    let labels = kinds_of(case);
    forms::calls(&row.input).iter().any(|(name, args)| {
        if name != command {
            return false;
        }
        let mut tokens: Vec<_> = form.split(',').collect();
        if tokens.last() == Some(&"...") {
            tokens.pop();
            if args.len() < tokens.len() {
                return false;
            }
            tokens.resize(args.len(), tokens.last().copied().unwrap_or(""));
        }
        tokens.len() == args.len()
            && tokens.iter().zip(args).all(|(&token, argument)| {
                let kind = || forms::arg_kind(argument, &labels);
                let equation = || argument.contains('=') && !argument.starts_with('{');
                match token {
                    "condition" => argument.contains(['<', '>']),
                    "equation" => equation(),
                    "expression" => true,
                    "list" => argument.starts_with('{') || kind() == Some(Kind::List),
                    "matrix" => cas_matrix_argument(case, argument),
                    "number" => kind() == Some(Kind::Number),
                    "polynomial" => !equation() && kind() != Some(Kind::Number),
                    "variable" => {
                        argument.chars().next().is_some_and(char::is_alphabetic)
                            && argument.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                            && !labels.contains_key(argument)
                    }
                    _ => false,
                }
            })
    })
}

/// A matrix needs rows of the same nonzero length. A list label by itself
/// supplies no evidence about its shape, so inspect its recorded contents.
fn cas_matrix_argument(case: &Case, argument: &str) -> bool {
    let recorded_list = |label: &str| match case.snapshots.last()?.get(label)?.data.as_ref()? {
        ExpectedData::List(items) => Some(items),
        _ => None,
    };
    let widths = if let Some(rows) = geo_kernel::expr::list_literal_elements(argument) {
        rows.iter()
            .map(|row| {
                geo_kernel::expr::list_literal_elements(row)
                    .map(|items| items.len())
                    .or_else(|| recorded_list(row).map(Vec::len))
            })
            .collect::<Vec<_>>()
    } else if let Some(rows) = recorded_list(argument) {
        rows.iter()
            .map(|row| match &row.data {
                Some(ExpectedData::List(items)) => Some(items.len()),
                _ => None,
            })
            .collect()
    } else {
        return false;
    };
    matches!(widths.first(), Some(Some(width)) if *width > 0)
        && widths.iter().all(|width| width == &widths[0])
}

#[test]
fn forms_csv_lists_the_in_scope_commands_of_the_matrix() {
    let f = forms();
    let m = matrix();
    let in_scope: Vec<&String> = m
        .rows
        .iter()
        .filter(|r| r[1].is_empty() && r[4] != "out_of_scope")
        .map(|r| &r[0])
        .collect();
    let listed: Vec<&String> = f.keys().collect();
    let mut sorted = in_scope.clone();
    sorted.sort();
    assert_eq!(
        sorted, listed,
        "forms.csv and the in-scope rows of the matrix"
    );
    for r in &m.rows {
        if let Some(cf) = f.get(&r[0]) {
            assert_eq!(cf.group, r[2], "group of `{}`", r[0]);
        }
    }
}

/// Required source kinds for each wildcard transformation signature.
fn transformation_kinds(command: &str, form: &str) -> Option<&'static [Kind]> {
    use Kind::{
        Arc, Circle, Conic, Line, List, Point, PolyLine, Polygon, Ray, Sector, Segment, Vector,
    };

    const INVERSION: &[Kind] = &[Point, Line, Segment, Circle, Arc, Sector, List];
    const AFFINE: &[Kind] = &[
        Point, Line, Segment, Circle, Ray, Vector, Polygon, PolyLine, Arc, Sector, Conic, List,
    ];
    const AXIS: &[Kind] = &[
        Point, Line, Segment, Circle, Ray, Vector, Polygon, Arc, Sector, Conic, List,
    ];
    match (command, form) {
        ("Mirror", "any,circle") => Some(INVERSION),
        ("Mirror", "any,point" | "any,line")
        | ("Rotate", "any,number" | "any,number,point")
        | ("Translate", "any,vector") => Some(AFFINE),
        ("Shear", "any,line,number" | "any,vector,number")
        | ("Stretch", "any,vector" | "any,line,number") => Some(AXIS),
        _ => None,
    }
}

fn transformed_kinds<'a>(
    case: &'a Case,
    names: &'a BTreeMap<String, String>,
    command: &'a str,
    suffix: &'a str,
) -> impl Iterator<Item = Kind> + 'a {
    let labels = kinds_of(case);
    case.script.iter().filter_map(move |line| {
        let (label, rhs) = line.split_once('=')?;
        let (call, args) = rhs.trim().split_once('(')?;
        if names.get(call)? != command
            || !case
                .snapshots
                .iter()
                .any(|objects| objects.get(label.trim()).is_some_and(|o| o.data.is_some()))
        {
            return None;
        }
        let args = forms::split_args(args.trim_end().strip_suffix(')')?);
        let (src, rest) = args.split_first()?;
        let rest: Vec<_> = rest
            .iter()
            .map(|arg| forms::arg_kind(arg, &labels))
            .collect();
        forms::form_matches(suffix, &rest)
            .then(|| forms::arg_kind(src, &labels))
            .flatten()
    })
}

/// These signatures use a wildcard for a family of compatible operands.
fn numeric_wildcard(command: &str, form: &str) -> bool {
    matches!(
        (command, form),
        ("Dot" | "Relation", "any,any")
            | ("Defined", "any")
            | ("Name" | "ConstructionStep", "any")
            | ("IsInRegion", "point,region")
            | ("Function", "function,any,number,number")
            | (
                "Derivative",
                "function,any" | "curve,any" | "function,any,number" | "curve,any,number"
            )
            | ("Iteration" | "IterationList", "function,any,...")
            | ("If", "function,any,...")
            | ("CountIf", "any,any,list")
            | ("KeepIf", "boolean,any,list")
            | ("Distance" | "ClosestPoint", "path,point" | "point,path")
            | ("PointIn", "region")
            | (
                "BarChart",
                "number,number,any,number,number,number"
                    | "number,number,any,number,number,number,number"
            )
            | (
                "Histogram" | "HistogramRight",
                "boolean,list,list,boolean,number,any"
            )
    )
}

#[test]
fn every_evidence_row_is_backed() {
    let f = forms();
    let m = matrix();
    let names = names(&m);
    let cases = harness_cases();
    let plain_gaps = gaps::load().unwrap_or_else(|e| panic!("{e}"));
    let giac_gaps = gaps::load_giac().unwrap_or_else(|e| panic!("{e}"));
    let differences = forms::difference_rows(&read("DIFFERENCES.md"));
    let mut errors = Vec::new();
    for e in evidence() {
        let what = format!("`{}` `{}`", e.command, e.form);
        let gaps = if e.giac { &giac_gaps } else { &plain_gaps };
        if e.giac {
            // Done with Giac only when every recorded case calling the form
            // agrees with Giac.
            for case in cases.values() {
                if gaps.contains_key(&case.id)
                    && !e.forced_gaps.contains(&case.id)
                    && case_uses_form(case, lines_of(&e), &names, &e.command, &e.form)
                {
                    errors.push(format!(
                        "{what}: `{}` calls it and is a known gap with Giac",
                        case.id
                    ));
                }
            }
        }
        let Some(cf) = f.get(&e.command) else {
            errors.push(format!("{what}: no such in-scope command in forms.csv"));
            continue;
        };
        if !cf.forms.contains(&e.form) {
            errors.push(format!("{what}: forms.csv has no such form"));
            continue;
        }
        if e.refusal && e.cases.is_empty() {
            errors.push(format!(
                "{what}: a refused form needs a case that refuses it"
            ));
            continue;
        }
        if let Some(d) = &e.difference {
            if let Err(msg) = forms::check_difference(d, &e.command, &e.form, &differences) {
                errors.push(format!("{what}: DIFFERENCES.md: {msg}"));
            }
            if e.cases.is_empty() {
                continue;
            }
        }
        let required = transformation_kinds(&e.command, &e.form);
        if forms::is_wildcard(&e.form)
            && required.is_none()
            && e.difference.is_none()
            && !numeric_wildcard(&e.command, &e.form)
        {
            errors.push(format!(
                "{what}: golden cases do not cover this wildcard form"
            ));
            continue;
        }
        let mut covered = BTreeSet::new();
        for id in &e.cases {
            let Some(case) = cases.get(id) else {
                errors.push(format!("{what}: no golden case `{id}`"));
                continue;
            };
            if gaps.contains_key(id) {
                errors.push(format!("{what}: `{id}` is a known gap"));
            } else if cf.group == "cas" {
                if !cas_row_uses_form(case, &e.command, &e.form) {
                    errors.push(format!(
                        "{what}: `{id}` does not call it in a CAS row in this form"
                    ));
                }
            } else if !case_lines(case, lines_of(&e))
                .any(|line| forms::script_calls(std::slice::from_ref(line), &names, &e.command))
            {
                errors.push(format!("{what}: `{id}` does not use the command"));
            } else if let Some(required) = required {
                let suffix = e.form.strip_prefix("any,").unwrap();
                let kinds: Vec<_> = transformed_kinds(case, &names, &e.command, suffix)
                    .filter(|kind| required.contains(kind))
                    .map(|kind| kind.to_string())
                    .collect();
                if kinds.is_empty() {
                    errors.push(format!("{what}: `{id}` has no defined image in this form"));
                }
                covered.extend(kinds);
            } else if !case_uses_form(case, lines_of(&e), &names, &e.command, &e.form) {
                errors.push(format!("{what}: `{id}` does not call it in this form"));
            }
        }
        if let Some(required) = required.filter(|_| e.difference.is_none()) {
            for kind in required {
                if !covered.contains(&kind.to_string()) {
                    errors.push(format!("{what}: no case for source kind {kind}"));
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn matrix_counts_agree_with_forms_and_evidence() {
    let f = forms();
    let m = matrix();
    let mut done: BTreeMap<&str, usize> = BTreeMap::new();
    let ev = evidence();
    for e in &ev {
        *done.entry(e.command.as_str()).or_default() += 1;
    }
    let mut errors = Vec::new();
    for r in &m.rows {
        let (command, status, total, got) = (&r[0], &r[4], &r[5], &r[6]);
        if !r[1].is_empty() || status == "out_of_scope" {
            if !total.is_empty() || !got.is_empty() {
                errors.push(format!(
                    "`{command}`: an alias or out-of-scope row has no counts"
                ));
            }
            continue;
        }
        let Some(cf) = f.get(command) else {
            continue; // reported by the test of forms.csv
        };
        let want_total = cf.forms.len();
        let want_done = done.get(command.as_str()).copied().unwrap_or(0);
        if *total != want_total.to_string() || *got != want_done.to_string() {
            errors.push(format!(
                "`{command}`: forms {got}/{total}, forms.csv and the evidence give {want_done}/{want_total}"
            ));
        }
        // The counts alone decide the status.
        let want_status = if want_total > 0 && want_done == want_total {
            "done"
        } else if want_done > 0 {
            "partial"
        } else {
            "todo"
        };
        if status != want_status {
            errors.push(format!(
                "`{command}`: status `{status}` with {want_done}/{want_total}, expected `{want_status}`"
            ));
        }
    }
    assert!(
        errors.is_empty(),
        "regenerate docs/command-matrix.csv (tools/command-matrix/README.md):\n{}",
        errors.join("\n")
    );
}

/// `cargo test -p geo-golden --test command_forms print_giac_form_status
/// -- --ignored --nocapture` prints, for every form, how many recorded cases
/// call it and how many of those are known gaps with and without Giac.
#[test]
#[ignore]
fn print_giac_form_status() {
    let f = forms();
    let m = matrix();
    let names = names(&m);
    let cases = harness_cases();
    let plain = gaps::load().unwrap_or_else(|e| panic!("{e}"));
    let giac = gaps::load_giac().unwrap_or_else(|e| panic!("{e}"));
    let done: BTreeSet<(String, String)> = evidence()
        .into_iter()
        .map(|e| (e.command, e.form))
        .collect();
    for (command, cf) in &f {
        for form in &cf.forms {
            let which = if matches!(
                command.as_str(),
                "Solve" | "Solutions" | "NSolve" | "NSolutions"
            ) {
                Lines::Script
            } else {
                Lines::All
            };
            let using: Vec<&Case> = cases
                .values()
                .filter(|c| case_uses_form(c, which, &names, command, form))
                .collect();
            let gaps_plain = using.iter().filter(|c| plain.contains_key(&c.id)).count();
            let gaps_giac: Vec<&String> = using
                .iter()
                .filter(|c| giac.contains_key(&c.id))
                .map(|c| &c.id)
                .collect();
            if !using.is_empty()
                && gaps_giac.is_empty()
                && !done.contains(&(command.clone(), form.clone()))
            {
                let ids: Vec<&String> = using.iter().map(|c| &c.id).take(3).collect();
                println!("GIAC-DONE {command}|{form}|{ids:?}");
            }
            if gaps_plain != gaps_giac.len() || !done.contains(&(command.clone(), form.clone())) {
                println!(
                    "{command}({form}): {} cases, {gaps_plain} gaps, {} with Giac {:?}{}",
                    using.len(),
                    gaps_giac.len(),
                    gaps_giac.iter().take(4).collect::<Vec<_>>(),
                    if done.contains(&(command.clone(), form.clone())) {
                        " [done]"
                    } else {
                        ""
                    }
                );
            }
        }
    }
}

/// Prints evidence candidates; set GEOKERNEL_ALL_FORM_CANDIDATES to list
/// every matching case instead of the first three.
#[test]
#[ignore]
fn print_form_candidates() {
    let f = forms();
    let m = matrix();
    let names = names(&m);
    let cases = harness_cases();
    let gaps = gaps::load().unwrap_or_else(|e| panic!("{e}"));
    let limit = if std::env::var_os("GEOKERNEL_ALL_FORM_CANDIDATES").is_some() {
        usize::MAX
    } else {
        3
    };
    for (command, cf) in &f {
        for form in cf.forms.iter().filter(|f| !forms::is_wildcard(f)) {
            let ids: Vec<&String> = cases
                .values()
                .filter(|c| !gaps.contains_key(&c.id))
                .filter(|c| case_uses_form(c, Lines::All, &names, command, form))
                .map(|c| &c.id)
                .take(limit)
                .collect();
            if !ids.is_empty() {
                println!("\n[[form]]\ncommand = \"{command}\"\nform = \"{form}\"");
                println!("cases = {ids:?}");
            }
        }
    }
}

/// The label a line gives its object; `None` for a command that gives none.
fn assigned_label(line: &String) -> Option<String> {
    model::script_labels(std::slice::from_ref(line)).pop_first()
}

/// Whether the line labelled `own` makes `label`: itself, or an output
/// `p_{n}` of the line labelled `p`, `p_1` or `p_{1}`.
fn makes(own: &str, label: &str) -> bool {
    let prefix = |l: &str| l.split('_').next().unwrap_or(l).to_owned();
    own == label || (label.contains("_{") && prefix(own) == prefix(label))
}

/// The labels of `labels` a line may read. A name that is no label may be a
/// product of them (`ab`), so it reads every label it contains.
fn labels_read<'a>(line: &str, labels: &BTreeSet<&'a str>) -> BTreeSet<&'a str> {
    let mut read = BTreeSet::new();
    let mut rest = line;
    while let Some(start) = rest.find(char::is_alphabetic) {
        rest = &rest[start..];
        let mut depth = 0usize;
        let end = rest
            .char_indices()
            .find(|&(_, ch)| {
                match ch {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                depth == 0 && !(ch.is_alphanumeric() || matches!(ch, '_' | '}' | '\''))
            })
            .map_or(rest.len(), |(end, _)| end);
        let name = &rest[..end];
        rest = &rest[end..];
        if let Some(&label) = labels.get(name) {
            read.insert(label);
        } else if !rest.trim_start().starts_with('(') {
            read.extend(labels.iter().filter(|label| name.contains(**label)));
        }
    }
    read
}

/// The commands that move an object and evaluate what depends on it at the
/// moved places, where no recording compares it.
const MOVING_COMMANDS: [&str; 3] = ["Locus", "Maximize", "Minimize"];

/// The script lines to leave out of a case whose line `refused` the kernel
/// refuses, when all that is left agrees at every snapshot: that line and
/// those that read what it makes, and what later refused lines make. `None`
/// when the rest disagrees, or a step needs what is left out.
fn agrees_without(case: &Case, mut refused: usize) -> Option<Vec<usize>> {
    let own: Vec<Option<String>> = case.script.iter().map(assigned_label).collect();
    let labels: BTreeSet<&str> = case
        .snapshots
        .iter()
        .flat_map(|snapshot| snapshot.keys().map(String::as_str))
        .chain(own.iter().flatten().map(String::as_str))
        .collect();
    let reads: Vec<BTreeSet<&str>> = case
        .script
        .iter()
        .map(|line| labels_read(line, &labels))
        .collect();
    let mut dropped = BTreeSet::new();
    loop {
        dropped.insert(refused);
        for (i, read) in reads.iter().enumerate() {
            let reads_dropped = dropped.iter().any(|&d: &usize| {
                let made = own[d].as_deref();
                d < i && made.is_some_and(|made| read.iter().any(|read| makes(made, read)))
            });
            if reads_dropped {
                dropped.insert(i);
            }
        }
        let made = |label: &str| {
            let mut made = dropped.iter().filter_map(|&d| own[d].as_deref());
            made.any(|own| makes(own, label))
        };
        let mut rest = case.clone();
        let mut line = 0..;
        rest.script
            .retain(|_| !dropped.contains(&line.next().unwrap()));
        for snapshot in &mut rest.snapshots {
            snapshot.retain(|label, _| !made(label));
        }
        if rest.script.is_empty() {
            return None;
        }
        let mismatches = replay(&rest).mismatches;
        let Some(first) = mismatches.first() else {
            return Some(dropped.into_iter().collect());
        };
        // another refused line, in the numbering of the shortened script
        let n: usize = first.label.strip_prefix("script line ")?.parse().ok()?;
        refused = (0..case.script.len())
            .filter(|i| !dropped.contains(i))
            .nth(n - 1)?;
    }
}

/// The lines of a known gap that its mismatches speak against: those that
/// make a disagreeing object, and those that make an object they read unless
/// the recording compares that object and it agrees. A line that moves an
/// object (see [`MOVING_COMMANDS`]) speaks against all it reads. A refused
/// script line, where the replay stops before it compares anything, speaks
/// against itself and the lines that read what it makes when the rest of the
/// case agrees without them (see [`agrees_without`]). Every line is returned
/// when a mismatch names no line: an extra output or a CAS cell.
fn disagreeing_lines<'a>(case: &'a Case, gap: &gaps::KnownGap) -> Vec<&'a String> {
    let lines: Vec<&String> = case_lines(case, Lines::All).collect();
    let refused = gap.mismatches.first().and_then(|first| {
        let n = first.strip_prefix("0:script line ")?;
        (gap.mismatches.len() == 1).then(|| n.parse::<usize>().ok())?
    });
    if let Some(refused) = refused {
        return match agrees_without(case, refused - 1) {
            Some(dropped) => dropped.into_iter().map(|i| &case.script[i]).collect(),
            None => lines,
        };
    }
    let own: Vec<Option<String>> = lines.iter().map(|line| assigned_label(line)).collect();
    let labels: BTreeSet<&str> = case
        .snapshots
        .iter()
        .flat_map(|snapshot| snapshot.keys().map(String::as_str))
        .chain(own.iter().flatten().map(String::as_str))
        .collect();
    let reads: Vec<BTreeSet<&str>> = lines.iter().map(|l| labels_read(l, &labels)).collect();
    let mut found: BTreeSet<usize> = BTreeSet::new();
    // A label, and whether all it reads counts too.
    let mut wanted: Vec<(&str, bool)> = Vec::new();
    for mismatch in &gap.mismatches {
        let what = mismatch.split_once(':').map_or("", |(_, what)| what);
        let Some(&label) = labels.get(what) else {
            return lines;
        };
        wanted.push((label, false));
    }
    let mut seen: BTreeSet<(&str, bool)> = wanted.iter().copied().collect();
    while let Some((label, all)) = wanted.pop() {
        if !own.iter().flatten().any(|own| makes(own, label)) {
            return lines;
        }
        for (i, own) in own.iter().enumerate() {
            let writes = match own {
                Some(own) => makes(own, label),
                // A command without a label may change what it names.
                None => reads[i].contains(label),
            };
            if !writes {
                continue;
            }
            found.insert(i);
            let all = all
                || forms::calls(lines[i])
                    .iter()
                    .any(|(name, _)| MOVING_COMMANDS.contains(&name.as_str()));
            for &read in &reads[i] {
                let agrees = !all
                    && case.snapshots.iter().any(|s| s.contains_key(read))
                    && !gap
                        .mismatches
                        .iter()
                        .any(|m| m.split_once(':').is_some_and(|(_, what)| what == read));
                if !agrees && seen.insert((read, all)) {
                    wanted.push((read, all));
                }
            }
        }
    }
    found.into_iter().map(|i| lines[i]).collect()
}

/// A form counts as done only when every recorded line that may call it
/// agrees or has a declared forced difference: no other case of `known-gaps.toml` may call a form of
/// `form-evidence.toml` on one of its [`disagreeing_lines`]. A call reaches a form as
/// [`forms::script_may_use_form`] reads it, so a circle reaches a `conic`
/// form and a nested call of unknown kind any form its arity fits, unless the call shows
/// another form of the command exactly.
/// A row marked `giac` is checked against the gaps that remain with the
/// Giac backend (`known-gaps-giac.toml` applied).
#[test]
fn no_done_form_is_called_by_a_known_gap() {
    let f = forms();
    let m = matrix();
    let names = names(&m);
    let cases = harness_cases();
    let plain_gaps = gaps::load().unwrap_or_else(|e| panic!("{e}"));
    let giac_gaps = gaps::load_giac().unwrap_or_else(|e| panic!("{e}"));
    let against = |gaps: &'_ gaps::Gaps| -> BTreeMap<String, Vec<String>> {
        let lines = |id: &String| {
            let against = disagreeing_lines(cases.get(id)?, &gaps[id]);
            Some((id.clone(), against.into_iter().cloned().collect()))
        };
        gaps.keys().filter_map(lines).collect()
    };
    let (plain_against, giac_against) = (against(&plain_gaps), against(&giac_gaps));
    let mut errors = Vec::new();
    for e in evidence() {
        let Some(cf) = f.get(&e.command) else {
            continue; // reported by every_evidence_row_is_backed
        };
        // A form that is done only with Giac is held to the gaps with Giac.
        let (gaps, against) = if e.giac {
            (&giac_gaps, &giac_against)
        } else {
            (&plain_gaps, &plain_against)
        };
        let which = lines_of(&e);
        let calling: BTreeSet<&str> = gaps
            .keys()
            .filter(|id| {
                cases.get(*id).is_some_and(|case| {
                    if cf.group == "cas" {
                        return cas_row_uses_form(case, &e.command, &e.form);
                    }
                    let kinds = kinds_of(case);
                    let against = &against[*id];
                    case_lines(case, which).any(|line| {
                        against.contains(line)
                            && forms::script_may_use_form(
                                std::slice::from_ref(line),
                                &kinds,
                                &names,
                                &e.command,
                                &cf.forms,
                                &e.form,
                            )
                    })
                })
            })
            .map(String::as_str)
            .collect();
        let mut allowed = BTreeSet::new();
        for id in &e.forced_gaps {
            if !calling.contains(id.as_str()) || !gaps[id].reason.starts_with("Forced:") {
                errors.push(format!(
                    "`{}` `{}`: `{id}` must call the form and have a forced gap",
                    e.command, e.form
                ));
            } else if !allowed.insert(id.as_str()) {
                errors.push(format!(
                    "`{}` `{}`: forced gap `{id}` is listed twice",
                    e.command, e.form
                ));
            }
        }
        let unlisted: Vec<_> = calling.difference(&allowed).copied().collect();
        if !unlisted.is_empty() {
            errors.push(format!(
                "`{}` `{}` is done, but known gaps call it: {}",
                e.command,
                e.form,
                unlisted.join(", ")
            ));
        }
    }
    assert!(
        errors.is_empty(),
        "{} done forms are called by known gaps; remove their rows from \
         tools/command-matrix/form-evidence.toml:\n{}",
        errors.len(),
        errors.join("\n")
    );
}

#[test]
fn redefinitions_and_rejections_count_as_calls() {
    let text = r#"{"schema":4,"generator":"format-sample","upstream_commit":null,
      "cases":[{"id":"x","group":"g",
      "script":["A = (0, 0)", "k = Circle(A, 1)", "d = 1"],
      "steps":[{"action":"initial"},
               {"action":"redefine","line":"d = Radius(k)"},
               {"action":"reject","line":"e = Transpose(A)"}],
      "snapshots":[
        {"A":{"type":"point","defined":true,"x":0.0,"y":0.0},
         "k":{"type":"circle","defined":true,"cx":0.0,"cy":0.0,"r":1.0},
         "d":{"type":"number","defined":true,"value":1.0}},
        {"A":{"type":"point","defined":true,"x":0.0,"y":0.0},
         "k":{"type":"circle","defined":true,"cx":0.0,"cy":0.0,"r":1.0},
         "d":{"type":"number","defined":true,"value":1.0}},
        {"A":{"type":"point","defined":true,"x":0.0,"y":0.0},
         "k":{"type":"circle","defined":true,"cx":0.0,"cy":0.0,"r":1.0},
         "d":{"type":"number","defined":true,"value":1.0}}]}]}"#;
    let file = model::parse_file(text, "sample").unwrap_or_else(|e| panic!("{e}"));
    let case = &file.cases[0];
    let names = names(&matrix());
    let lines = |which| case_lines(case, which).cloned().collect::<Vec<_>>();
    assert!(lines(Lines::All).contains(&"d = Radius(k)".to_string()));
    assert!(lines(Lines::Script).contains(&"d = Radius(k)".to_string()));
    assert!(!lines(Lines::Rejected).contains(&"d = Radius(k)".to_string()));
    assert!(lines(Lines::Rejected).contains(&"e = Transpose(A)".to_string()));
    let kinds = kinds_of(case);
    let reaches = |which, command: &str, form: &str| {
        case_lines(case, which).any(|line| {
            forms::script_may_use_form(
                std::slice::from_ref(line),
                &kinds,
                &names,
                command,
                &forms()[command].forms,
                form,
            )
        })
    };
    assert!(reaches(Lines::All, "Radius", "conic"));
    assert!(reaches(Lines::Script, "Radius", "conic"));
    assert!(!reaches(Lines::Rejected, "Radius", "conic"));
}

#[test]
fn cas_matrix_evidence_rejects_flat_lists() {
    let cases = harness_cases();
    assert!(!cas_row_uses_form(
        &cases["cascell-stackclose-008"],
        "Eigenvalues",
        "matrix"
    ));
    assert!(cas_row_uses_form(
        &cases["cas-eigenvalues-001"],
        "Eigenvalues",
        "matrix"
    ));
}

#[test]
fn a_gap_speaks_against_the_lines_its_mismatches_depend_on() {
    let text = r#"{"schema":4,"generator":"format-sample","upstream_commit":null,
      "cases":[{"id":"x","group":"g",
      "script":["a = 1", "b = Floor(a)", "c = Ceil(b)", "d = Round(a)",
                "p = Pair(c)", "l = Minimize(c, a)"],
      "steps":[{"action":"initial"}],
      "snapshots":[
        {"a":{"type":"number","defined":true,"value":1.0},
         "b":{"type":"number","defined":true,"value":1.0},
         "c":{"type":"number","defined":true,"value":1.0},
         "d":{"type":"number","defined":true,"value":1.0},
         "p_{1}":{"type":"number","defined":true,"value":1.0},
         "p_{2}":{"type":"number","defined":true,"value":1.0},
         "l":{"type":"number","defined":true,"value":1.0}}]}]}"#;
    let file = model::parse_file(text, "sample").unwrap_or_else(|e| panic!("{e}"));
    let case = &file.cases[0];
    let against = |mismatches: &[&str]| -> Vec<&str> {
        let gap = gaps::KnownGap {
            reason: "sample".to_owned(),
            mismatches: mismatches.iter().map(|m| (*m).to_owned()).collect(),
            kernel: None,
        };
        disagreeing_lines(case, &gap)
            .into_iter()
            .map(String::as_str)
            .collect()
    };
    let all: Vec<&str> = case.script.iter().map(String::as_str).collect();
    // the input agrees, so only the line itself
    assert_eq!(against(&["0:c"]), ["c = Ceil(b)"]);
    // a disagreeing input counts as well
    assert_eq!(against(&["0:c", "0:b"]), ["b = Floor(a)", "c = Ceil(b)"]);
    // an output of a command with several outputs
    assert_eq!(against(&["0:p_{2}"]), ["p = Pair(c)"]);
    // what a command evaluates at moved places is not compared
    assert_eq!(
        against(&["0:l"]),
        ["a = 1", "b = Floor(a)", "c = Ceil(b)", "l = Minimize(c, a)"]
    );
    // an object no line names, and a mismatch that is no object
    assert_eq!(against(&["0:q"]), all);
    assert_eq!(against(&["0:output"]), all);
}

/// A refused line speaks against itself and what reads it when the rest of
/// the case agrees, and against the whole case when it does not.
#[test]
fn a_refused_line_speaks_against_what_reads_it() {
    let against = |script: &str, b: f64| -> Vec<String> {
        let text = format!(
            r#"{{"schema":4,"generator":"format-sample","upstream_commit":null,
              "cases":[{{"id":"x","group":"g","script":{script},
              "steps":[{{"action":"initial"}}],
              "snapshots":[
                {{"a":{{"type":"number","defined":true,"value":1.0}},
                 "b":{{"type":"number","defined":true,"value":{b:?}}},
                 "c":{{"type":"number","defined":true,"value":1.0}},
                 "d":{{"type":"number","defined":true,"value":1.0}}}}]}}]}}"#
        );
        let file = model::parse_file(&text, "sample").unwrap_or_else(|e| panic!("{e}"));
        let case = &file.cases[0];
        let refused = replay(case).mismatches;
        let gap = gaps::KnownGap {
            reason: "sample".to_owned(),
            mismatches: [format!("0:{}", refused[0].label)].into(),
            kernel: None,
        };
        let mut lines: Vec<String> = disagreeing_lines(case, &gap).into_iter().cloned().collect();
        lines.sort();
        lines
    };
    let script = r#"["a = 1", "c = NoCommand(a)", "b = Max(a, 0)", "d = Max(c, 0)"]"#;
    assert_eq!(against(script, 1.0), ["c = NoCommand(a)", "d = Max(c, 0)"]);
    assert_eq!(against(script, 2.0).len(), 4);
    // a second refused line
    let script = r#"["a = 1", "c = NoCommand(a)", "b = Max(a, 0)", "d = NoOther(a)"]"#;
    assert_eq!(against(script, 1.0), ["c = NoCommand(a)", "d = NoOther(a)"]);
}
