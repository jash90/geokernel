// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java (renameLabelInScripts)
//   source/shared/common/src/main/java/org/geogebra/common/plugin/script/GgbScript.java (renameGeo)
//   source/shared/common/src/main/java/org/geogebra/common/util/StringUtil.java (wholeWordTokenize)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The scripts of the objects of an inserted file, which act on the labels
//! the insert gives. A control keeps its scripts in the line that defines
//! it, any other object in a saved property.

use super::Names;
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
/// a prime is no word: a script that names it keeps the old name.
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
pub(super) fn rename(scripts: &mut [ControlScript], names: &Names) {
    for script in scripts {
        if script.language == GGBSCRIPT && matches!(&*script.event, CLICK | UPDATE) {
            script.text = renamed(&script.text, names);
        }
    }
}

/// The line of a control with the labels in its scripts renamed, `None` for
/// a line without scripts.
pub(super) fn renamed_control(line: &str, names: &Names) -> Result<Option<String>, String> {
    let line = split_comment(line).0;
    let Some(split) = line.find('=') else {
        return Ok(None);
    };
    let (label, rhs) = line.split_at(split + 1);
    let rhs = rhs.trim();
    if !rhs.starts_with('$') {
        return Ok(None);
    }
    let Some((form, fields)) = split_call(rhs) else {
        return Ok(None);
    };
    let own = match form {
        "$button" => 1,
        "$checkBox" | "$inputBox" => 2,
        _ => return Ok(None),
    };
    if fields.len() <= own {
        return Ok(None);
    }
    let (own, scripts) = fields.split_at(own);
    let mut scripts = decode_scripts(scripts)?;
    rename(&mut scripts, names);
    let own = own.iter().map(|field| (*field).to_owned());
    let fields: Vec<String> = own.chain(encode_scripts(&scripts)).collect();
    Ok(Some(format!("{label} {form}({})", fields.join(", "))))
}
