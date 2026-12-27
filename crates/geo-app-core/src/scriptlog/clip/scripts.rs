// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java (renameLabelInScripts)
//   source/shared/common/src/main/java/org/geogebra/common/plugin/script/GgbScript.java (renameGeo)
//   source/shared/common/src/main/java/org/geogebra/common/util/StringUtil.java (wholeWordTokenize)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The scripts of copied objects. The click and update GGBScripts of an
//! inserted file name the labels the insert gives; its other scripts keep
//! the names of the file. A control has its scripts in the line that
//! defines it, any other object in a saved property; that property also
//! replaces the scripts of a control when they are edited.

use super::{Construction, Kind, Names, Op, Property};
use geo_kernel::kernel::control::{
    decode_scripts, encode_scripts, ControlScript, CLICK, GGBSCRIPT, UPDATE,
};
use geo_kernel::script::{is_letter, split_call, split_comment};

/// A character of a word, of which the reference reads UTF-16 code units
/// (`StringUtil.isLetterOrDigitOrUnderscore`).
fn is_word(c: char) -> bool {
    // the digits that are no letters of its table
    matches!(c, '_' | '0'..='9' | '\u{ff10}'..='\u{ff19}') || u16::try_from(c).is_ok_and(is_letter)
}

/// `text` with every whole word that is a label renamed, also in quoted
/// texts and comments, but not directly before `[`. A label with braces or
/// a prime is no word, only its parts are: `A'` stays as it is unless `A` is
/// renamed.
fn renamed(text: &str, names: &Names) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(is_word) {
        let (between, word) = rest.split_at(start);
        out.push_str(between);
        let end = word.find(|c| !is_word(c)).unwrap_or(word.len());
        let (word, after) = word.split_at(end);
        let new = names.get(word).filter(|_| !after.starts_with('['));
        out.push_str(new.map_or(word, String::as_str));
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Renames the labels in `scripts`: those of a click and an update in
/// GGBScript only.
fn rename(mut scripts: Vec<ControlScript>, names: &Names) -> Vec<ControlScript> {
    for script in &mut scripts {
        if script.language == GGBSCRIPT && matches!(&*script.event, CLICK | UPDATE) {
            script.text = renamed(&script.text, names);
        }
    }
    scripts
}

/// `line` with the scripts `change` makes of those in it, if it defines a
/// control with scripts.
fn change_control(
    line: &mut String,
    change: impl FnOnce(&str, Vec<ControlScript>) -> Vec<ControlScript>,
) -> Result<(), String> {
    let body = split_comment(line).0;
    let Some((label, rhs)) = body.split_once('=') else {
        return Ok(());
    };
    let rhs = rhs.trim();
    let Some((form, fields)) = rhs.starts_with('$').then(|| split_call(rhs)).flatten() else {
        return Ok(());
    };
    let own = match form {
        "$button" => 1,
        "$checkBox" | "$inputBox" => 2,
        _ => return Ok(()),
    };
    if fields.len() <= own {
        return Ok(());
    }
    let (own, scripts) = fields.split_at(own);
    let scripts = change(form, decode_scripts(scripts)?);
    let own = own.iter().map(|field| (*field).to_owned());
    let fields: Vec<String> = own.chain(encode_scripts(&scripts)).collect();
    *line = format!("{label}= {form}({})", fields.join(", "));
    Ok(())
}

/// Lets the scripts of an inserted object name the new labels.
pub(super) fn rename_in(op: &mut Op, names: &Names) -> Result<(), String> {
    match op {
        Op::Define(entry) => {
            change_control(&mut entry.line, |_, scripts| rename(scripts, names))?;
        }
        Op::SavedProperty(property) => {
            if let Property::ObjectScripts { scripts, .. } = &mut **property {
                *scripts = rename(std::mem::take(scripts), names);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Takes the scripts from an object that is copied, `false` when nothing is
/// left of `op`. The copy of a boolean or a text keeps its scripts, which
/// `getStyleXML` of `GeoBoolean` and `GeoText` always writes.
pub(super) fn take_from(op: &mut Op, c: &Construction) -> Result<bool, String> {
    match op {
        Op::Define(entry) => {
            change_control(&mut entry.line, |form, scripts| match form {
                "$checkBox" => scripts,
                _ => Vec::new(),
            })?;
        }
        Op::SavedProperty(property) => {
            if let Property::Appearance { style, .. } = &mut **property {
                // Keep the static object colour and alpha. The conditional
                // channels are absent from GeoElement.appendObjectColorXML.
                style.dynamic = Default::default();
            }
            if let Property::ObjectScripts { label, .. } = &**property {
                let keeps = |id| matches!(c.kind(id), Kind::Boolean | Kind::Text);
                return Ok(c.id(label).is_some_and(keeps));
            }
        }
        _ => {}
    }
    Ok(true)
}
