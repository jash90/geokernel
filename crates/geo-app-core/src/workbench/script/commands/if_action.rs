//! A standalone If whose alternatives are scripting actions.

use super::{computed, lookup, Workbench};
use crate::workbench::script::{call, MAX_DEPTH};

pub(in crate::workbench::script) fn matches(args: &[&str], depth: usize) -> bool {
    let (pairs, otherwise) = args.as_chunks::<2>();
    !pairs.is_empty()
        && depth < MAX_DEPTH
        && pairs
            .iter()
            .map(|pair| pair[1])
            .chain(otherwise.iter().copied())
            .all(|branch| {
                call(branch).is_some_and(|(name, args)| {
                    if name.eq_ignore_ascii_case("If") {
                        matches(&args, depth + 1)
                    } else {
                        lookup(name).is_some() && !computed(name, &args)
                    }
                })
            })
}

pub(in crate::workbench::script) fn run(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (pairs, otherwise) = args.as_chunks::<2>();
    let mut chosen = None;
    for &[condition, branch] in pairs {
        if w.boolean_argument(condition)? && chosen.is_none() {
            chosen = Some(branch);
        }
    }
    if let Some(branch) = chosen.or_else(|| otherwise.first().copied()) {
        w.charged_line()?;
        w.script_argument(branch)?;
    }
    Ok(())
}
