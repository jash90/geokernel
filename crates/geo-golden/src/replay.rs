//! Replays a golden case on `geo-kernel` and compares every snapshot.

use crate::compare::{
    compare_arc, compare_conic, compare_extra, compare_list, compare_locus, compare_sampled,
    compare_stroke, line_scale_agrees, numbers_agree, Sign,
};
use crate::model::{
    implicit_output, indexed_prefix, label_prefix, CasAction, CasViewStep, Case, SpreadsheetAction,
    SpreadsheetStep, Step,
};
use geo_app_core::workbench::Workbench;
use geo_kernel::{script, Construction, Def, Kind, SplineFault};

/// One disagreement between GeoGebra and the kernel.
#[derive(Debug, Clone, PartialEq)]
pub struct Mismatch {
    pub step: usize,
    pub label: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Debug, Default)]
pub struct CaseOutcome {
    pub mismatches: Vec<Mismatch>,
    pub sign_agree: usize,
    pub sign_disagree: usize,
    /// Defined lines whose raw coefficients equal GeoGebra's (see
    /// [`line_scale_agrees`]); counted, never a failure.
    pub scale_agree: usize,
    /// Labels of the defined lines whose raw coefficients differ from
    /// GeoGebra's, once per snapshot.
    pub scale_disagree: Vec<String>,
    /// Defined conics whose raw matrix agrees with GeoGebra's.
    pub conic_raw_agree: usize,
    /// Defined conics whose matrix agrees with GeoGebra's up to a factor.
    pub conic_scaled_agree: usize,
    /// Defined conics on both sides.
    pub conic_compared: usize,
}

fn failure(step: usize, label: &str, expected: &str, actual: String) -> Mismatch {
    Mismatch {
        step,
        label: label.into(),
        expected: expected.into(),
        actual,
    }
}

pub fn replay(case: &Case) -> CaseOutcome {
    with_cas_of(case, || replay_case(case))
}

/// Runs the replay of `case` with the CAS switched off for a `nocas` topic,
/// which the harness records without the reference's CAS.
fn with_cas_of(case: &Case, run: impl FnOnce() -> CaseOutcome) -> CaseOutcome {
    if case.id.contains("-nocas-") {
        geo_kernel::expr::without_cas(run)
    } else {
        run()
    }
}

fn replay_case(case: &Case) -> CaseOutcome {
    if case.casview.is_some()
        || case.spreadsheet.is_some()
        || case.steps.iter().any(|step| {
            matches!(
                step,
                Step::Delete { .. }
                    | Step::ReloadGgb
                    | Step::SliderAnimation { .. }
                    | Step::Undo
                    | Step::Redo
                    | Step::Reload
                    | Step::SetScript { .. }
                    | Step::SymbolicInput { .. }
                    | Step::Click { .. }
                    | Step::DragEnd { .. }
                    | Step::EditorKey { .. }
                    | Step::EditorSubmit { .. }
                    | Step::Run { .. }
                    | Step::Look { .. }
            )
        })
    {
        return replay_document(case);
    }
    let mut out = CaseOutcome::default();
    let mut c = Construction::new();
    if let Some([xmin, xmax, ymin, ymax, xscale, yscale]) = case.view {
        c.set_locus_view(xmin, xmax, ymin, ymax, xscale, yscale);
    }
    let mut boundary_outputs = script::BoundaryOutputs::default();
    let mut former = std::collections::HashMap::new();
    for (i, line) in case.script.iter().enumerate() {
        let before = c.len();
        let step_before = c.step();
        match script::exec(&mut c, line) {
            Ok(Some(id)) if c.len() > before => {
                boundary_outputs.record(&c, line, id, c.len() - before)
            }
            Ok(_) => {}
            Err(e) => {
                out.mismatches.push(failure(
                    0,
                    &format!("script line {}", i + 1),
                    "the kernel runs the line",
                    format!("`{line}`: {e}"),
                ));
                return out;
            }
        }
        if c.step() != step_before {
            boundary_outputs.grow_after_step(&mut c, |_, _, _| {});
        }
    }
    let implicit_outputs: Vec<_> = case
        .script
        .iter()
        .filter_map(|line| implicit_output(line, &case.snapshots[0]).map(|(label, _)| label))
        .collect();
    for (i, (step, snapshot)) in case.steps.iter().zip(&case.snapshots).enumerate() {
        if let Step::Append { line } = step {
            let before = c.len();
            match script::exec(&mut c, line) {
                Ok(Some(id)) if c.len() > before => {
                    boundary_outputs.record(&c, line, id, c.len() - before);
                }
                result => {
                    out.mismatches.push(failure(
                        i,
                        "step",
                        "the kernel appends the definition",
                        format!("{result:?}"),
                    ));
                    return out;
                }
            }
        }
        match apply(&mut c, step) {
            Ok(Some(id)) => {
                boundary_outputs.grow(&mut c, id, |_, _, _| {});
            }
            Ok(None) => {}
            Err(e) => {
                out.mismatches
                    .push(failure(i, "step", "the kernel applies the step", e));
                return out;
            }
        }
        if !implicit_outputs.is_empty() {
            for label in c.ids().map(|id| c.label(id)) {
                if !snapshot.contains_key(label)
                    && implicit_outputs.iter().any(|base| {
                        label == *base || indexed_prefix(label) == Some(label_prefix(base))
                    })
                {
                    out.mismatches.push(failure(
                        i,
                        label,
                        "no output",
                        "unexpected command output".into(),
                    ));
                }
            }
        }
        // The harness reads an output whose label its command freed under
        // the label it had (`Session.recordGrowingPoints`), also after the
        // command labels it again.
        for id in c.ids() {
            let label = c.label(id);
            if !label.starts_with('\0') && former.get(label) != Some(&id) {
                former.insert(label.to_owned(), id);
            }
        }
        compare_snapshot(&mut out, &c, i, snapshot, &former);
    }
    if let Some(row) = &case.cascell {
        let result = c.evaluate_cas_row(&row.input);
        for (label, expected, actual) in [
            ("output", &row.output, result.text),
            ("latex", &row.latex, result.latex),
        ] {
            if expected != &actual {
                out.mismatches.push(failure(0, label, expected, actual));
            }
        }
    }
    out
}

fn replay_document(case: &Case) -> CaseOutcome {
    replay_steps(case, false)
}

/// [`replay`] of a document case with every `run` step typed into the input
/// bar: the harness records `run` through `processAlgebraCommandNoExceptionHandling`,
/// the entry of the input bar, without the script's lookup.
pub fn replay_typed(case: &Case) -> CaseOutcome {
    with_cas_of(case, || replay_steps(case, true))
}

fn replay_steps(case: &Case, typed: bool) -> CaseOutcome {
    let mut out = CaseOutcome::default();
    let mut document = Workbench::default();
    if let Err(error) = document.load_script(&case.script.join("\n")) {
        out.mismatches
            .push(failure(0, "script", "the document loads", error));
        return out;
    }
    // The reference harness runs the scripts of its cases.
    document.set_scripts_allowed(true);
    crate::look::open_default_view(&mut document);
    let undo = case.steps.iter().any(|s| matches!(s, Step::Undo));
    for (i, (step, snapshot)) in case.steps.iter().zip(&case.snapshots).enumerate() {
        let id = |label: &str| step_target(document.construction(), label);
        let result = match step {
            Step::Initial => Ok(()),
            Step::ReloadGgb => document
                .reload_current_ggb()
                .map(|()| document.set_scripts_allowed(true)),
            Step::SliderAnimation { label, options } => {
                check_slider_animation(&document, label, options)
            }
            Step::Add { line } | Step::Redefine { line } | Step::Append { line } => {
                document.run_line(line)
            }
            Step::AnchorText { label, point } => document.run_lines(&[format!(
                "$textProperties({label}, -, -, -, -, -, point, {point})"
            )]),
            Step::Undo => document
                .undo()
                .then_some(())
                .ok_or_else(|| "cannot undo".into()),
            Step::Redo => document
                .redo()
                .then_some(())
                .ok_or_else(|| "cannot redo".into()),
            Step::Reload => {
                let snapshot = document.snapshot_text();
                let camera = document.current_view();
                let restored = document.restore_text(&snapshot);
                // The window saves its camera apart from the document.
                document.set_camera(camera);
                restored.and_then(|rejected| {
                    if rejected.is_empty() {
                        Ok(())
                    } else {
                        Err(format!("snapshot rejected lines: {rejected:?}"))
                    }
                })
            }
            Step::Reject { line, error } => match document.run_line(line) {
                Ok(()) => Err("the document accepted the line".into()),
                Err(e) => match error {
                    Some(want) if *want != e => Err(format!(
                        "expected the rejection `{want}` of `{line}`, got `{e}`"
                    )),
                    _ => Ok(()),
                },
            },
            Step::Delete { label } => id(label)
                .is_some_and(|id| document.delete(id))
                .then_some(())
                .ok_or_else(|| format!("cannot delete `{label}`")),
            Step::Move { label, x, y, fault } => id(label)
                .and_then(|id| document.try_move_point(id, *x, *y))
                .map(|_| ())
                .ok_or_else(|| format!("cannot move `{label}`"))
                .and_then(|()| check_fault(document.construction(), label, *fault)),
            Step::SetNumber {
                label,
                value,
                fault,
            } => id(label)
                .is_some_and(|id| {
                    // The workbench reports whether an edit changed the document.
                    // A same-value set of a free number can also succeed.
                    document.set_number(id, *value)
                        || matches!(document.construction().def(id), Def::Number(old)
                            if old.to_bits() == value.to_bits())
                })
                .then_some(())
                .ok_or_else(|| format!("cannot set `{label}`"))
                .and_then(|()| check_fault(document.construction(), label, *fault)),
            Step::SetSliderBounds { .. } => {
                Err("unexpected slider bounds edit in a deletion case".into())
            }
            Step::OutlyingIntersections { label, allowed } => {
                let raw = if *allowed { "true" } else { "false" };
                // The properties dialog's edit: journaled, so undo reverts it.
                document
                    .edit_property(
                        std::slice::from_ref(label),
                        geo_app_core::properties::Field::OutlyingIntersections,
                        raw,
                        None,
                    )
                    .map_err(|error| {
                        format!("cannot set outlying intersections of `{label}`: {error:?}")
                    })
            }
            Step::SymbolicInput { label, on } => document
                .edit_property(
                    std::slice::from_ref(label),
                    geo_app_core::properties::Field::Symbolic,
                    &on.to_string(),
                    None,
                )
                .map_err(|error| format!("{error:?}")),
            Step::SetScript { label, event, text } => document
                .attach_script(label, event, text)
                .map_err(|error| format!("cannot attach the script to `{label}`: {error}")),
            Step::Click { label, reported } => {
                document.notice = None;
                document
                    .click(label, None)
                    .map_err(|error| format!("cannot click `{label}`: {error}"))
                    .and_then(|_changed| {
                        check_reported(
                            document.notice.is_some(),
                            document.notice.as_deref(),
                            *reported,
                            "click",
                            label,
                        )
                    })
            }
            Step::EditorSubmit { label, text, valid } => {
                let field = document.construction().id(label);
                match field {
                    Some(field) if document.construction().symbolic_mode(field) => {
                        let submitted = document.submit_editor(field, text);
                        document.store_undo_point();
                        let c = document.construction();
                        let field = c.id(label);
                        let accepted =
                            field.is_some_and(|id| c.input_box_temporary_text(id).is_none());
                        if accepted != *valid || submitted.is_ok() != *valid {
                            Err(format!("editor {label} submission {text:?}: expected valid={valid}, got accepted={accepted}, result {submitted:?}"))
                        } else {
                            Ok(())
                        }
                    }
                    _ => Err(format!("expected a symbolic input box {label}")),
                }
            }
            Step::EditorKey {
                label,
                key,
                text,
                content,
                valid,
                reported,
            } => {
                document.notice = None;
                let c = document.construction();
                let angle = c
                    .id(label)
                    .and_then(|id| c.editable_input_box_link(id))
                    .is_some_and(|id| c.kind(id) == Kind::Angle);
                let mut draft = text.clone();
                let degree = angle
                    && key.as_deref().is_some_and(|ch| {
                        geo_app_core::workbench::editor_add_degree(&mut draft, ch)
                    });
                document.validate_editor_input(label, &draft).and_then(|(actual, accepted)| {
                    if actual != *content || accepted != *valid {
                        return Err(format!("editor {label} input {draft:?}: expected ({content:?}, {valid}), got ({actual:?}, {accepted})"));
                    }
                    if !matches!(key.as_deref(), Some("Left" | "Right")) {
                        let mut name = label.clone();
                        if degree {
                            document.editor_key_in_box(&mut name, &draft)?;
                        }
                        document.editor_key_in_box(&mut name, &draft)?;
                    }
                    check_reported(document.notice.is_some(), document.notice.as_deref(), *reported, "editor_key", label)
                })
            }
            Step::DragEnd { label, reported } => {
                document.notice = None;
                match document.construction().id(label) {
                    Some(id) => {
                        document.begin_gesture();
                        document.end_drag(Some(id), true);
                        // the harness sends the event alone, then stores
                        document.store_undo_point();
                        check_reported(
                            document.notice.is_some(),
                            document.notice.as_deref(),
                            *reported,
                            "drag_end",
                            label,
                        )
                    }
                    None => Err(format!("unknown object `{label}`")),
                }
            }
            Step::Run {
                line,
                reported,
                message,
            } => {
                document.notice = None;
                let error = if typed {
                    document.run_line(line).err()
                } else {
                    document.run_command(line).err()
                };
                check_reported(
                    error.is_some() || document.notice.is_some(),
                    document.notice.as_deref(),
                    *reported,
                    "run",
                    line,
                )
                .and_then(|()| check_exception(error.as_deref(), message.as_deref(), line))
            }
            Step::Look { label, seen } => crate::look::check(&document, label.as_deref(), seen),
            Step::Animate { frames, fps } => {
                // the harness steps a timer that was not started too
                let started = document.construction().animation_running();
                if !started {
                    document.set_animation_running(true);
                }
                for _ in 0..*frames {
                    document.animate(fps.unwrap_or(30.0));
                }
                if !started {
                    document.set_animation_running(false);
                }
                // GoldenGenerator explicitly calls storeUndoInfo after
                // the entire "animate" action when the case uses undo.
                if undo {
                    document.store_undo_point();
                }
                Ok(())
            }
            Step::Animation {
                label,
                mode: None,
                speed: None,
                step: None,
                random: None,
                seed: None,
                playing: Some(playing),
            } => {
                let result = document
                    .edit_property(
                        std::slice::from_ref(label),
                        geo_app_core::properties::Field::Animating,
                        if *playing { "true" } else { "false" },
                        None,
                    )
                    .map_err(|error| format!("animation of `{label}`: {error:?}"));
                document.set_animation_running(true);
                result
            }
            Step::Animation { .. } => Err("unexpected animation in a deletion case".into()),
        };
        crate::look::publish_view(&mut document);
        if let Err(error) = result {
            out.mismatches
                .push(failure(i, "step", "the document applies the step", error));
            break;
        }
        let c = document.construction();
        for label in case.snapshots[..i]
            .iter()
            .flat_map(|previous| previous.keys())
        {
            if !snapshot.contains_key(label) && c.id(label).is_some() {
                out.mismatches
                    .push(failure(i, label, "no object", "object survives".into()));
            }
        }
        compare_snapshot(&mut out, c, i, snapshot, &Default::default());
        // These recordings list every labelled object after each step. A line
        // alone (`h = Line(A, P)`) is listed here before it is defined.
        let waits = case.group == "waitinggroups";
        if waits || case.group == "lateoutputs" || case.id == "outlying-commontangent-001" {
            for id in document.object_ids() {
                let label = c.label(id);
                let alone = c.output_slots(id).is_none_or(|slots| slots.len() < 2);
                let passes = waits && alone && !c.value(id).is_defined();
                if !snapshot.contains_key(label) && !passes {
                    out.mismatches
                        .push(failure(i, label, "no object", "unexpected label".into()));
                }
            }
        }
    }
    if let Some(actions) = &case.casview {
        replay_cas_view(&mut document, &mut out, actions);
    }
    if let Some(actions) = &case.spreadsheet {
        replay_spreadsheet(&mut document, &mut out, actions);
    }
    out
}

/// A script's errors: the reference reported one (`reported`), and so
/// must the document, or neither did.
fn check_reported(
    failed: bool,
    notice: Option<&str>,
    reported: bool,
    step: &str,
    what: &str,
) -> Result<(), String> {
    match (reported, failed) {
        (true, false) => Err(format!(
            "the reference reported an error of the {step}, the document none"
        )),
        (false, true) => Err(format!(
            "the document reported an error of the {step} (`{what}`) the reference did not: {}",
            notice.unwrap_or_default()
        )),
        _ => Ok(()),
    }
}

/// Compares the two errors of an update that ended with an exception: the
/// assignment failed, or the input of a command is wrong. The other errors
/// of the kernel have texts of their own.
fn check_exception(error: Option<&str>, message: Option<&str>, line: &str) -> Result<(), String> {
    const FAILED: &str = "Redefinition failed";
    match error {
        Some(error @ (FAILED | "Please check your input"))
            if (error == FAILED) != (message == Some(FAILED)) =>
        {
            Err(format!(
                "`{line}` reported `{error}`, the reference {message:?}"
            ))
        }
        _ => Ok(()),
    }
}

/// The animation properties of one object, in the order the harness sets
/// them: the type, the speed, the increment, the random flag, the seed,
/// then whether it plays, which also starts the timer (the Animation On
/// menu item).
fn animate_properties(c: &mut Construction, step: &Step) -> Result<Option<geo_kernel::Id>, String> {
    let Step::Animation {
        label,
        mode,
        speed,
        step,
        random,
        seed,
        playing,
    } = step
    else {
        unreachable!("only the `animation` step reaches here");
    };
    let id = c
        .id(label)
        .ok_or_else(|| format!("unknown object `{label}`"))?;
    // The reference sets the type and the playing flag without complaint
    // on an object that cannot animate: it then simply does not move.
    if let Some(mode) = mode {
        c.set_animation_mode(id, *mode);
    }
    if let Some(speed) = speed {
        c.set_animation_speed(id, speed)
            .map_err(|error| format!("speed of `{label}`: {error}"))?;
    }
    if let Some(step) = step {
        c.set_animation_step(id, step)
            .map_err(|error| format!("increment of `{label}`: {error}"))?;
    }
    if let Some(random) = random {
        if !c.set_slider_random(id, *random) {
            return Err(format!("`{label}` is not a free number"));
        }
    }
    if let Some(seed) = seed {
        c.set_random_seed(*seed);
    }
    if let Some(playing) = playing {
        c.set_animation_playing(id, *playing);
        c.set_animation_running(true);
    }
    Ok(None)
}

fn check_slider_animation(
    document: &Workbench,
    label: &str,
    options: &crate::model::AnimationOptions,
) -> Result<(), String> {
    let bytes = document
        .export_ggb(None)
        .map_err(|error| error.to_string())?;
    // The oracle reads slider.getXML() before reopening. Validate the
    // import as well, but compare the attributes actually saved. Reading
    // a NaN step makes it automatic and a missing angle step becomes 1°.
    let imported = geo_import::import(&bytes).map_err(|error| error.to_string())?;
    let loaded = imported
        .slider_animation
        .get(label)
        .ok_or_else(|| format!("no imported animation for `{label}`"))?;
    let xml = geo_import::archive::extract_xml(&bytes).map_err(|error| error.to_string())?;
    let actual = geo_import::xml::parse(&xml)
        .map_err(|error| error.to_string())?
        .items
        .into_iter()
        .find_map(|item| match item {
            geo_import::xml::Item::Element(el) if el.label == label => el.slider_animation,
            _ => None,
        })
        .ok_or_else(|| format!("no saved animation for `{label}`"))?;
    let number = |source: &str| document.construction().numeric_value(source);
    let c = document.construction();
    let default_step = c
        .id(label)
        .and_then(|id| c.default_slider_step(id))
        .map(|n| n.to_string());
    let loaded_step = match options.step.as_deref() {
        Some(s) if matches!(s, "?" | "NaN") || number(s).is_some_and(f64::is_nan) => None,
        None => default_step.as_deref(),
        step => step,
    };
    for (name, actual, expected) in [
        ("step", actual.step.as_deref(), options.step.as_deref()),
        ("speed", actual.speed.as_deref(), options.speed.as_deref()),
        ("reopened step", loaded.step.as_deref(), loaded_step),
        (
            "reopened speed",
            loaded.speed.as_deref(),
            options.speed.as_deref(),
        ),
    ] {
        if actual != expected {
            let equal = actual
                .and_then(number)
                .zip(expected.and_then(number))
                .is_some_and(|(a, b)| crate::compare::numbers_agree(a, b));
            if !equal {
                return Err(format!(
                    "animation {name} for `{label}`: expected {expected:?}, got {actual:?}"
                ));
            }
        }
    }
    Ok(())
}

fn replay_spreadsheet(
    document: &mut Workbench,
    out: &mut CaseOutcome,
    actions: &[SpreadsheetStep],
) {
    use geo_app_core::spreadsheet::{Analysis, Selection};
    use geo_kernel::spreadsheet::Address;
    use std::collections::BTreeMap;
    let mut analysis = None;
    let mut sheet = crate::sheet::Sheet::default();
    if actions.iter().any(|step| step.flags.is_some()) {
        crate::sheet::label_points_only(document);
    }
    for (i, step) in actions.iter().enumerate() {
        let address = |cell: Option<&str>| {
            Address::parse(cell.expect("validated address")).expect("validated address")
        };
        let applied = match step.action {
            SpreadsheetAction::Command => {
                let line = step.input.as_deref().unwrap();
                if let Some(("SetValue", args)) = script::split_call(line) {
                    match args.as_slice() {
                        [label, value] => document.construction().id(label)
                            .zip(document.construction().numeric_value(value))
                            .filter(|&(id, value)| document.set_number(id, value))
                            .map(|_| ())
                            .ok_or_else(|| "cannot set the cell value".into()),
                        _ => Err("SetValue needs a cell and a number".into()),
                    }
                } else if let Some(("SetCoords", args)) = script::split_call(line) {
                    match args.as_slice() {
                        [label, x, y] => {
                            let c = document.construction();
                            c.id(label)
                                .zip(c.numeric_value(x))
                                .zip(c.numeric_value(y))
                                .filter(|&((id, x), y)| document.move_point(id, x, y))
                                .map(|_| ())
                                .ok_or_else(|| "cannot move the cell point".into())
                        }
                        _ => Err("SetCoords needs a cell and two coordinates".into()),
                    }
                } else {
                    document.run_line(line)
                }
            }
            SpreadsheetAction::Visibility | SpreadsheetAction::Show => {
                let label = step.cell.as_deref().unwrap();
                document.construction().id(label).map_or_else(
                    || Err(format!("missing cell {label}")),
                    |id| {
                        let show = step.action == SpreadsheetAction::Show;
                        if document.is_visible(id) != show {
                            document.toggle_visible(id);
                        }
                        Ok(())
                    },
                )
            }
            // The desktop cell editor reports a refused input in a dialog
            // and leaves the sheet as it was; the recorded cells say what
            // the sheet holds afterwards.
            SpreadsheetAction::Edit => {
                let _ = document
                    .edit_spreadsheet_cell(address(step.cell.as_deref()), step.input.as_deref().unwrap());
                Ok(())
            }
            SpreadsheetAction::Drag => geo_kernel::spreadsheet::drag_line(
                document.construction(),
                address(step.cell.as_deref()),
                address(step.target.as_deref()),
            )
            .and_then(|line| document.run_line(&line.ok_or("empty drag source")?)),
            SpreadsheetAction::AnalyzeOneVariable => Analysis::new(Selection::cells(
                address(step.cell.as_deref()),
                address(step.target.as_deref()),
            ))
            .map(|new| analysis = Some(new))
            .map_err(|error| format!("{error:?}")),
            SpreadsheetAction::Reload => document
                .export_ggb(None)
                .map_err(|e| e.to_string())
                .and_then(|bytes| document.load_bytes(&bytes, "Spreadsheet round trip")),
            SpreadsheetAction::EqualsRequired => document.load_bytes(
                br#"<geogebra><spreadsheetView><layout equalsRequired="true"/></spreadsheetView><construction/></geogebra>"#,
                "Spreadsheet equals required",
            ),
            SpreadsheetAction::DegreeMode => document.load_bytes(
                br#"<geogebra><kernel><angleUnit val="degree"/></kernel><construction/></geogebra>"#,
                "Spreadsheet degree mode",
            ),
            SpreadsheetAction::Load => {
                document.load_bytes(step.input.as_deref().unwrap().as_bytes(), "Spreadsheet file")
            }
            SpreadsheetAction::ObserveFlags | SpreadsheetAction::ObserveOrder => Ok(()),
            SpreadsheetAction::Undo => document
                .undo()
                .then_some(())
                .ok_or_else(|| "cannot undo".into()),
            SpreadsheetAction::Redo => document
                .redo()
                .then_some(())
                .ok_or_else(|| "cannot redo".into()),
            _ => sheet.apply(document, step),
        };
        if let Err(error) = applied {
            out.mismatches
                .push(failure(i, "spreadsheet", "the action applies", error));
            return;
        }
        if matches!(
            step.action,
            SpreadsheetAction::Load | SpreadsheetAction::Reload
        ) {
            analysis = None;
        }
        if let (Some(expected), Some(analysis)) = (&step.analysis, &mut analysis) {
            use crate::compare::numbers_agree;
            match analysis.refresh(document.construction()) {
                Ok(actual) => {
                    if actual.values.len() != expected.values.len()
                        || actual
                            .values
                            .iter()
                            .zip(&expected.values)
                            .any(|(&got, &want)| !numbers_agree(got, want))
                    {
                        out.mismatches.push(failure(
                            i,
                            "analysis.values",
                            &format!("{:?}", expected.values),
                            format!("{:?}", actual.values),
                        ));
                    }
                    for (row, &got) in expected.rows.iter().zip(&actual.rows) {
                        let want = row.raw_value().expect("validated statistic");
                        if !(want.is_nan() && got.is_nan() || numbers_agree(got, want)) {
                            out.mismatches.push(failure(
                                i,
                                &format!("analysis.{}", row.id),
                                &want.to_string(),
                                got.to_string(),
                            ));
                        }
                    }
                }
                Err(error) => out.mismatches.push(failure(
                    i,
                    "analysis",
                    "one-variable summary",
                    format!("{error:?}"),
                )),
            }
        }
        if let Some(view) = &step.view {
            let actual = document.spreadsheet_view().map(|sheet| sheet.grid());
            let expected = (view.show_grid, view.first_column_width);
            let actual = actual.map(|grid| (grid.show_lines, f64::from(grid.columns.edge(1))));
            if actual != Some(expected) {
                out.mismatches.push(failure(
                    i,
                    "view",
                    &format!("{expected:?}"),
                    format!("{actual:?}"),
                ));
            }
        }
        let c = document.construction();
        if let Some(visible) = &step.visible {
            for (label, expected) in visible {
                let shown = c.id(label).map(|id| document.is_visible(id));
                if shown != Some(*expected) {
                    out.mismatches.push(failure(
                        i,
                        label,
                        &format!("visibility {expected}"),
                        format!("visibility {shown:?}"),
                    ));
                }
            }
        }
        let cells: BTreeMap<_, _> = c
            .spreadsheet_cells()
            .map(|(address, _)| (address.label(), document.spreadsheet_display(address)))
            .collect();
        for (label, expected) in &step.cells {
            if cells.get(label) != Some(expected) {
                out.mismatches.push(failure(
                    i,
                    label,
                    expected,
                    cells
                        .get(label)
                        .cloned()
                        .unwrap_or_else(|| "no cell".into()),
                ));
            }
        }
        for (label, value) in &cells {
            if !step.cells.contains_key(label) {
                out.mismatches
                    .push(failure(i, label, "no cell", value.clone()));
            }
        }
        for (label, expected) in &step.outputs {
            let result = c
                .id(label)
                .ok_or_else(|| "no object".into())
                .and_then(|id| crate::compare::compare_construction_object(expected, c, id));
            if let Err(error) = result {
                out.mismatches
                    .push(failure(i, label, &format!("{expected:?}"), error));
            }
        }
        for (what, expected, actual) in crate::sheet::flag_differences(document, step) {
            out.mismatches.push(failure(i, &what, &expected, actual));
        }
        for (what, expected, actual) in step.sheet.differences(document) {
            out.mismatches.push(failure(i, &what, &expected, actual));
        }
    }
}

fn replay_cas_view(document: &mut Workbench, out: &mut CaseOutcome, actions: &[CasViewStep]) {
    for (i, step) in actions.iter().enumerate() {
        let row = step.row - 1;
        let applied = match step.action {
            CasAction::Evaluate | CasAction::Edit | CasAction::StaticEdit => {
                document.submit_cas(row, step.input.as_deref().expect("validated CAS input"))
            }
            CasAction::Delete => document.delete_cas(row),
            CasAction::Undo => document.undo(),
            CasAction::Redo => document.redo(),
            CasAction::Enter => {
                let mut app = geo_app_core::app::App::new(std::mem::take(document), None);
                app.edit_cas_row(row);
                app.submit_cas_input();
                *document = app.wb;
                document.cas_rows().len() > row
            }
            CasAction::Load => {
                let cells = step
                    .xml
                    .as_deref()
                    .unwrap()
                    .repeat(step.repeat.unwrap_or(1));
                let xml = format!("<geogebra><construction>{cells}</construction></geogebra>");
                document.load_bytes(xml.as_bytes(), "CAS recording").is_ok()
            }
            CasAction::Visibility => {
                let tag = step.view_xml.as_deref().unwrap();
                let xml = format!(
                    "<geogebra><gui><perspectives><perspective id=\"tmp\"><views>\
                    {tag}</views></perspective></perspectives></gui><construction/></geogebra>"
                );
                let mut saved = Workbench::default();
                saved.load_bytes(xml.as_bytes(), "CAS perspective").unwrap();
                let app = geo_app_core::app::App::new(saved, None);
                if app.show_cas != step.visible.unwrap() {
                    out.mismatches.push(failure(
                        i,
                        "visible",
                        &step.visible.unwrap().to_string(),
                        app.show_cas.to_string(),
                    ));
                }
                true
            }
        };
        if !applied {
            out.mismatches.push(failure(
                i,
                "action",
                "CAS action applied",
                format!("{:?} was refused", step.action),
            ));
            return;
        }
        let actual = document.cas_rows();
        if actual.len() != step.rows.len() {
            out.mismatches.push(failure(
                i,
                "rows",
                &step.rows.len().to_string(),
                actual.len().to_string(),
            ));
        }
        for (n, (expected, actual)) in step.rows.iter().zip(actual).enumerate() {
            for (field, expected, actual) in [
                ("input", &expected.input, &actual.input),
                ("output", &expected.output, &actual.output.text),
                ("latex", &expected.latex, &actual.output.latex),
            ] {
                if expected != actual {
                    out.mismatches.push(failure(
                        i,
                        &format!("{}.{field}", n + 1),
                        expected,
                        actual.clone(),
                    ));
                }
            }
            if let Some(expected) = expected.number {
                let actual = if actual.unevaluated {
                    cas_number(&actual.output.text)
                } else {
                    actual.output.exact.as_deref().and_then(cas_number)
                };
                if !actual.is_some_and(|actual| numbers_agree(expected, actual)) {
                    out.mismatches.push(failure(
                        i,
                        &format!("{}.number", n + 1),
                        &expected.to_string(),
                        format!("{actual:?}"),
                    ));
                }
            }
        }
    }
}

/// With the same forms the harness records, read the exact scalar without
/// rounding it to the current algebra display precision.
fn cas_number(exact: &str) -> Option<f64> {
    if let Some((num, den)) = exact.split_once('/') {
        Some(num.trim().parse::<f64>().ok()? / den.trim().parse::<f64>().ok()?)
    } else {
        exact.parse().ok()
    }
}

fn compare_snapshot(
    out: &mut CaseOutcome,
    c: &Construction,
    i: usize,
    snapshot: &std::collections::BTreeMap<String, crate::model::Expected>,
    former: &std::collections::HashMap<String, geo_kernel::Id>,
) {
    for (label, expected) in snapshot {
        let Some(id) = c.id(label).or_else(|| former.get(label).copied()) else {
            out.mismatches.push(failure(
                i,
                label,
                &format!("{expected:?}"),
                "no such object".into(),
            ));
            continue;
        };
        let actual = c.value(id);
        if matches!(c.kind(id), geo_kernel::Kind::Arc | geo_kernel::Kind::Sector) {
            let data = c.arc(id);
            if let Err(why) = compare_arc(expected, c.kind(id), &actual, data.as_ref()) {
                out.mismatches.push(failure(
                    i,
                    label,
                    &format!("{expected:?}"),
                    format!("{actual:?} ({why})"),
                ));
            }
            continue;
        }
        if c.kind(id) == Kind::Locus {
            if let Err(why) = compare_locus(expected, Kind::Locus, &actual, c.locus(id)) {
                out.mismatches.push(failure(
                    i,
                    label,
                    &format!("{expected:?}"),
                    format!("{actual:?} ({why})"),
                ));
            }
            continue;
        }
        if c.kind(id) == Kind::PenStroke {
            let data = c.stroke(id);
            if let Err(why) = compare_stroke(expected, Kind::PenStroke, &actual, data) {
                out.mismatches.push(failure(
                    i,
                    label,
                    &format!("{expected:?}"),
                    format!("{actual:?} ({why})"),
                ));
            }
            continue;
        }
        if c.kind(id) == geo_kernel::Kind::Conic {
            let data = c.conic(id);
            let (result, agreement) = compare_conic(expected, c.kind(id), &actual, data.as_ref());
            if let Some(a) = agreement {
                out.conic_compared += 1;
                out.conic_raw_agree += usize::from(a.raw);
                out.conic_scaled_agree += usize::from(a.up_to_scale);
            }
            if let Err(why) = result {
                out.mismatches.push(failure(
                    i,
                    label,
                    &format!("{expected:?}"),
                    format!("{actual:?} ({why})"),
                ));
            }
            continue;
        }
        match line_scale_agrees(expected, &actual) {
            Some(true) => out.scale_agree += 1,
            Some(false) => out.scale_disagree.push(label.clone()),
            None => {}
        }
        let vertices: Vec<_> = c.vertices(id).collect();
        let sample = |x| c.function_value(id, x);
        let outcome = if c.kind(id) == Kind::List {
            compare_list(c, expected, Kind::List, c.elements(id))
        } else if c.kind(id) == Kind::PieChart {
            crate::compare::compare_pie(expected, c.chart(id).and_then(|d| d.pie.as_ref()))
        } else if matches!(
            c.kind(id),
            Kind::Text | Kind::InputBox | Kind::FunctionNVar | Kind::Curve | Kind::ImplicitCurve
        ) {
            compare_extra(c, id, expected)
        } else {
            compare_sampled(expected, c.kind(id), &actual, &vertices, Some(&sample))
        };
        match outcome {
            Ok(Sign::Agrees) => out.sign_agree += 1,
            Ok(Sign::Flipped) => out.sign_disagree += 1,
            Ok(Sign::NotApplicable) => {}
            Err(why) => out.mismatches.push(failure(
                i,
                label,
                &format!("{expected:?}"),
                format!("{actual:?} ({why})"),
            )),
        }
    }
}

fn apply(c: &mut Construction, step: &Step) -> Result<Option<geo_kernel::Id>, String> {
    match step {
        Step::Initial | Step::Append { .. } => Ok(None),
        Step::SetScript { .. }
        | Step::SymbolicInput { .. }
        | Step::Click { .. }
        | Step::DragEnd { .. }
        | Step::EditorKey { .. }
        | Step::EditorSubmit { .. }
        | Step::Run { .. }
        | Step::Look { .. } => unreachable!("document step"),
        Step::AnchorText { label, point } => script::exec(
            c,
            &format!("$textProperties({label}, -, -, -, -, -, point, {point})"),
        ),
        Step::Delete { .. }
        | Step::ReloadGgb
        | Step::SliderAnimation { .. }
        | Step::Undo
        | Step::Redo
        | Step::Reload => {
            unreachable!("document step")
        }
        Step::Move { label, x, y, fault } => {
            let id = c.id(label).ok_or(format!("unknown object `{label}`"))?;
            let recomputed = c
                .move_point(id, *x, *y)
                .map_err(|e| format!("move `{label}`: {e}"))?;
            check_fault(c, label, *fault)?;
            Ok((recomputed > 0).then_some(id))
        }
        Step::SetNumber {
            label,
            value,
            fault,
        } => {
            let id = step_target(c, label).ok_or(format!("unknown object `{label}`"))?;
            let recomputed = c
                .set_number(id, *value)
                .map_err(|e| format!("set `{label}`: {e}"))?;
            check_fault(c, label, *fault)?;
            Ok((recomputed > 0).then_some(id))
        }
        Step::Add { line } => {
            if script::assignment_target(c, line).is_some() {
                return Err(format!("expected an assignment to a new label: {line}"));
            }
            script::exec(c, line)?;
            Ok(None)
        }
        Step::Redefine { line } => {
            let id = script::assignment_target(c, line)
                .ok_or_else(|| format!("expected an assignment to an existing label: {line}"))?;
            // An assigned constant sets the value of a slider.
            let sets_slider = script::is_slider_assignment(c, line);
            match script::exec(c, line)? {
                Some(replaced) if replaced == id => Ok(Some(id)),
                None if sets_slider => Ok(Some(id)),
                _ => Err(format!("expected one replacement: {line}")),
            }
        }
        Step::SetSliderBounds { label, min, max } => {
            script::saved::Property::SliderBounds {
                label: label.clone(),
                bounds: [Some(min.to_string()), Some(max.to_string())],
            }
            .apply(c)?;
            Ok(None)
        }
        Step::OutlyingIntersections { label, allowed } => {
            let id = c.id(label).ok_or(format!("unknown object `{label}`"))?;
            c.set_allow_outlying_intersections(id, *allowed)
                .map(|recomputed| (recomputed > 0).then_some(id))
                .map_err(|e| format!("outlying intersections of `{label}`: {e}"))
        }
        Step::Animation { .. } => animate_properties(c, step),
        Step::Animate { frames, fps } => {
            let fps = fps.unwrap_or(geo_kernel::kernel::animation::MAX_ANIMATION_FRAME_RATE);
            let started = c.animation_running();
            c.set_animation_running(true);
            for _ in 0..*frames {
                c.animate(fps);
            }
            if !started {
                c.set_animation_running(false);
            }
            Ok(None)
        }
        Step::Reject { line, error } => {
            let len = c.len();
            match script::exec(c, line) {
                Err(e) if c.len() == len => match error {
                    Some(want) if *want != e => Err(format!(
                        "expected the rejection `{want}` of `{line}`, got `{e}`"
                    )),
                    _ => Ok(None),
                },
                _ => Err(format!("expected rejection without new objects: {line}")),
            }
        }
    }
}

/// The update of the free object `label` ends with the exception the
/// reference recorded, and with none where it recorded none.
fn check_fault(c: &Construction, label: &str, want: Option<SplineFault>) -> Result<(), String> {
    let got = step_target(c, label).and_then(|id| c.update_fault(id));
    if got == want {
        return Ok(());
    }
    Err(format!(
        "the update of `{label}` ended with {got:?}, the reference's with {want:?}"
    ))
}

/// The object a step names, as the harness's `Kernel.lookupLabel` finds it:
/// the label, else its other index form (`c_1` for `c_{1}` and back,
/// `StringUtil.labelVariants`).
fn step_target(c: &Construction, label: &str) -> Option<geo_kernel::Id> {
    c.id(label).or_else(|| {
        let (base, index) = label.split_once('_')?;
        let other = match index.strip_prefix('{').and_then(|i| i.strip_suffix('}')) {
            Some(index) => format!("{base}_{index}"),
            None => format!("{base}_{{{index}}}"),
        };
        c.id(&other)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::parse_file;

    #[test]
    fn a_rejection_with_a_stated_error_checks_it() {
        let fixture = |error: &str| {
            format!(
                r#"{{"schema":1,"generator":"ggb-harness","upstream_commit":"c",
                "cases":[{{"id":"r","group":"g","script":["a = 1"],
                "steps":[{{"action":"initial"}},{{"action":"reject","line":"b = Foo(1)","error":"{error}"}}],
                "snapshots":[{{"a":{{"type":"number","defined":true,"value":1.0}}}},
                {{"a":{{"type":"number","defined":true,"value":1.0}}}}]}}]}}"#
            )
        };
        let wrong = parse_file(&fixture("no such error"), "t").unwrap();
        let outcome = replay(&wrong.cases[0]);
        assert_eq!(outcome.mismatches.len(), 1);
        let actual = outcome.mismatches[0].actual.clone();
        let error = actual
            .split(", got `")
            .nth(1)
            .and_then(|rest| rest.strip_suffix('`'))
            .unwrap()
            .replace('`', "\\u0060");
        let right = parse_file(&fixture(&error), "t").unwrap();
        assert!(replay(&right.cases[0]).mismatches.is_empty());
    }

    #[test]
    fn only_legacy_files_accept_an_angle_as_a_number() {
        let fixture = r#"{"schema":1,"generator":"format-sample","upstream_commit":null,
          "cases":[{"id":"sample","group":"expr","script":["a = 0°"],
          "steps":[{"action":"initial"}],
          "snapshots":[{"a":{"type":"number","defined":true,"value":0}}]}]}"#;
        let legacy = parse_file(fixture, "legacy example").unwrap();
        assert!(replay(&legacy.cases[0]).mismatches.is_empty());

        let current = fixture.replace("\"schema\":1", "\"schema\":2");
        let current = parse_file(&current, "current example").unwrap();
        let outcome = replay(&current.cases[0]);
        assert_eq!(outcome.mismatches.len(), 1);
        assert_eq!(outcome.mismatches[0].label, "a");
        assert!(outcome.mismatches[0]
            .actual
            .contains("type mismatch: expected number, got angle"));

        let typed = fixture
            .replace("\"schema\":1", "\"schema\":2")
            .replace("\"type\":\"number\"", "\"type\":\"angle\"");
        let typed = parse_file(&typed, "angle example").unwrap();
        assert!(replay(&typed.cases[0]).mismatches.is_empty());
    }
}
