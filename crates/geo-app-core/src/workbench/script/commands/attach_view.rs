// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAttachCopyToView.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `AttachCopyToView` with two arguments: the line keeps the corners the
//! view has now, so that a saved file and undo make the same copy again.

use super::{argument_error, count_error};
use crate::views::ViewId;
use crate::workbench::Workbench;
use geo_kernel::algo::attach::{corners, NAME};
use geo_kernel::script::{find_top_level, split_call};

pub(super) fn construct(
    w: &mut Workbench,
    label: Option<&str>,
    name: &str,
    args: &[&str],
) -> Option<Result<(), String>> {
    if !name.eq_ignore_ascii_case(NAME) {
        return None;
    }
    let stroke = args.first().copied().and_then(bezier_stroke);
    Some(match args {
        &[object, view] => attach(w, label, stroke.as_deref().unwrap_or(object), view),
        [object, rest @ ..] if rest.len() == 5 => {
            let object = stroke.as_deref().unwrap_or(object);
            let line = line(label, &[&[object], rest].concat().join(", "));
            w.run_definition(line)
        }
        _ => Err(count_error(NAME, "2 or 6")),
    })
}

/// The points of `PenStrokeBezier[x, y, code, ...]`, as the definition of a
/// copy shows the stroke that its command holds (`CmdPenStroke`).
fn bezier_stroke(object: &str) -> Option<String> {
    let coords = object.strip_prefix("PenStrokeBezier")?;
    let coords = coords
        .strip_prefix('[')
        .and_then(|coords| coords.strip_suffix(']'))
        .or_else(|| coords.strip_prefix('(')?.strip_suffix(')'))?;
    Some(format!("$penStroke({coords})"))
}

fn line(label: Option<&str>, args: &str) -> String {
    let label = label.map(|label| format!("{label} = ")).unwrap_or_default();
    format!("{label}{NAME}({args})")
}

fn attach(w: &mut Workbench, label: Option<&str>, object: &str, view: &str) -> Result<(), String> {
    let number = if view == "?" {
        0.0
    } else {
        let value = w.read(view)?;
        value
            .number(&w.construction)
            .or_else(|| {
                value
                    .boolean(&w.construction)
                    .map(|v| f64::from(u8::from(v)))
            })
            .ok_or_else(|| argument_error(object))?
    };
    let points = corners(&w.construction, number)?.join(", ");
    let before = w.construction.len();
    w.run_definition(line(label, &format!("{object}, {view}, {points}")))?;
    let target = if number as i32 == 2 {
        ViewId::Second
    } else {
        ViewId::First
    };
    let active = w.active_view();
    if target != active {
        let copy = w
            .construction
            .ids_from(before)
            .filter(|&id| !w.construction.label(id).starts_with('\0'))
            .last();
        if let Some(id) = copy {
            w.put_in_view(id, target, true);
            w.put_in_view(id, active, false);
        }
    }
    Ok(())
}

/// The label and the arguments of a line with the command.
fn parts(line: &str) -> Option<(Option<&str>, Vec<&str>)> {
    let (label, rhs) = match find_top_level(line, '=') {
        Some(at) => (Some(line[..at].trim()), line[at + 1..].trim()),
        None => (None, line),
    };
    let (name, args) = split_call(rhs)?;
    name.eq_ignore_ascii_case(NAME).then_some((label, args))
}

/// Whether the line of the input bar runs the command.
pub(crate) fn attaches_copy(line: &str) -> bool {
    parts(line).is_some()
}

impl Workbench {
    /// The command as a line of the input bar.
    pub(crate) fn attach_copy(&mut self, line: &str) -> Result<(), String> {
        let (label, args) = parts(line).ok_or_else(|| argument_error(line))?;
        construct(self, label, NAME, &args).unwrap_or(Ok(()))
    }
}
