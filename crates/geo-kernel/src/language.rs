//! The interface language of the texts the kernel words itself, such as
//! the conditions of `ProveDetails` (the reference's `Localization`). It is
//! English unless the application chooses another one at its start; the
//! golden data are recorded in English.

use std::sync::atomic::{AtomicU8, Ordering};

/// A language the kernel words its texts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Polish,
}

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// Sets the interface language of this process.
pub fn set_interface_language(language: Language) {
    LANGUAGE.store(language as u8, Ordering::Relaxed);
}

/// The interface language of this process.
pub fn interface_language() -> Language {
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::Polish,
        _ => Language::English,
    }
}

/// `Localization.getCommand`: the name of a command as the language writes
/// it; a name it does not translate stays as it is.
pub(crate) fn command(language: Language, name: &str) -> &str {
    if language == Language::English {
        return name;
    }
    match name {
        "AreCollinear" => "SąWspółliniowe",
        "AreConcurrent" => "SąWspółbieżne",
        "AreConcyclic" => "LeżąNaOkręgu",
        "AreCongruent" => "SąPrzystające",
        "AreEqual" => "SąRówne",
        "AreParallel" => "SąRównoległe",
        "ArePerpendicular" => "SąProstopadłe",
        _ => name,
    }
}

/// The keys of the menu texts the kernel and the relation tool word their
/// texts with.
pub const MENU_KEYS: &[&str] = &[
    "AandBareNotEqual",
    "TriangleABCnonDegenerate",
    "AIntersectsWithB",
    "AandBareNotPerpendicular",
    "AdoesNothaveTheSameLengthAsB",
    "CheckedNumerically",
    "AlwaysTrue",
    "TrueOnPartsFalseOnParts",
    "FalseInGeneral",
    "ConstructionNotDegenerate",
    "GenerallyTrueAcondB",
    "More",
    "Symbol.And",
];

/// The reference's own menu texts, as the pinned checkout's
/// `menu.properties` and `menu_pl.properties` hold them; a key a language
/// does not translate has the English text (the parent bundle).
fn menu(language: Language, key: &str) -> Option<&'static str> {
    let polish = match key {
        "AandBareNotEqual" => Some("%0 i %1 nie są równe"),
        "TriangleABCnonDegenerate" => Some("Trójkąt %0 jest niezdegenerowany"),
        "AIntersectsWithB" => Some("%0 przecina się z %1"),
        "AandBareNotPerpendicular" => Some("%0 i %1 nie są prostopadłe"),
        "AdoesNothaveTheSameLengthAsB" => Some("%0 nie ma tej samej długości co %1"),
        "CheckedNumerically" => Some("zbadane ilościowo"),
        "AlwaysTrue" => Some("(zawsze prawdziwe)"),
        "FalseInGeneral" => Some("(ogólnie fałsz)"),
        "ConstructionNotDegenerate" => Some("konstrukcja nie jest zdegenerowana"),
        "GenerallyTrueAcondB" => Some("Jest prawdą, że ogólnie: %0 pod warunkiem: %1"),
        "More" => Some("Więcej"),
        "Symbol.And" => Some("I"),
        _ => None,
    };
    if language == Language::Polish && polish.is_some() {
        return polish;
    }
    Some(match key {
        "AandBareNotEqual" => "%0 and %1 are not equal",
        "TriangleABCnonDegenerate" => "Triangle %0 is non-degenerate",
        "AIntersectsWithB" => "%0 intersects with %1",
        "AandBareNotPerpendicular" => "%0 and %1 are not perpendicular",
        "AdoesNothaveTheSameLengthAsB" => "%0 does not have the same length as %1",
        "CheckedNumerically" => "(checked numerically)",
        "AlwaysTrue" => "(always true)",
        "TrueOnPartsFalseOnParts" => "(true on parts, false on parts)",
        "FalseInGeneral" => "(false in general)",
        "ConstructionNotDegenerate" => "the construction is not degenerate",
        "GenerallyTrueAcondB" => "It is generally true that: %0 under the condition: %1",
        "More" => "More",
        "Symbol.And" => "And",
        _ => return None,
    })
}

/// `Localization.getPlain`: the menu text of `key` in the language with
/// `%0`, `%1`, ... replaced by `args`; a key without a text stays as it is.
pub fn plain(language: Language, key: &str, args: &[&str]) -> String {
    let Some(text) = menu(language, key) else {
        return key.to_owned();
    };
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some(index) = chars.peek().and_then(|d| d.to_digit(10)) {
                if let Some(arg) = args.get(index as usize) {
                    chars.next();
                    out.push_str(arg);
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

/// `GeoElement.indicesToHTML(label, false)`: an index after `_` (one
/// character, or the text in braces) as a smaller subscript, the rest with
/// the characters HTML needs escaped (`StringUtil.toHTMLString`).
pub(crate) fn indices_to_html(label: &str) -> String {
    const START: &str = "<sub><font size=\"-1\">";
    const END: &str = "</font></sub>";
    let chars: Vec<char> = label.chars().collect();
    let mut out = String::new();
    let mut depth = 0u32;
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '_' => {
                escape_html(&chars[start..i], &mut out);
                start = i + 1;
                depth += 1;
                out.push_str(START);
                if chars.get(start).is_some_and(|&c| c != '{') {
                    escape_html(&chars[start..start + 1], &mut out);
                    out.push_str(END);
                    depth -= 1;
                }
                i += 1;
                start += 1;
            }
            '}' if depth > 0 => {
                escape_html(&chars[start..i], &mut out);
                out.push_str(END);
                start = i + 1;
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < chars.len() {
        escape_html(&chars[start..], &mut out);
    }
    out
}

/// `StringUtil.toHTMLString(text, true)`, by UTF-16 units as Java counts.
fn escape_html(chars: &[char], out: &mut String) {
    use std::fmt::Write as _;
    let mut units = [0u16; 2];
    for &c in chars {
        for &unit in c.encode_utf16(&mut units).iter() {
            match unit {
                0x2F => out.push_str("&#x2F;"),
                0x3C => out.push_str("&lt;"),
                0x3E => out.push_str("&gt;"),
                32..=126 => out.push(char::from(unit as u8)),
                0x0A | 0x0D => out.push_str("<br/>\n"),
                0x09 => out.push_str("&nbsp;"),
                _ => {
                    let _ = write!(out, "&#{unit};");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_texts_take_their_arguments() {
        assert_eq!(
            plain(Language::Polish, "AandBareNotEqual", &["A", "B"]),
            "A i B nie są równe"
        );
        assert_eq!(plain(Language::English, "not", &[]), "not");
    }

    /// The pinned checkout's properties file `name` of the language, as
    /// `key = value` pairs (`\uXXXX` read), when `GEOGEBRA_SRC` names it.
    fn properties(name: &str) -> Option<std::collections::HashMap<String, String>> {
        let Some(source) = std::env::var_os("GEOGEBRA_SRC") else {
            println!("GEOGEBRA_SRC is not set; the texts are not compared");
            return None;
        };
        let path = std::path::Path::new(&source)
            .join("source/shared/common-jre/src/main/resources/org/geogebra/common/jre/properties")
            .join(name);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let mut map = std::collections::HashMap::new();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let mut out = String::new();
            let mut rest = value;
            while let Some(at) = rest.find("\\u") {
                out.push_str(&rest[..at]);
                let code = u32::from_str_radix(&rest[at + 2..at + 6], 16).unwrap();
                out.push(char::from_u32(code).unwrap());
                rest = &rest[at + 6..];
            }
            out.push_str(rest);
            map.insert(key.trim().to_owned(), out);
        }
        Some(map)
    }

    #[test]
    fn the_texts_are_the_reference_translations() {
        for (language, suffix) in [(Language::English, ""), (Language::Polish, "_pl")] {
            let Some(menu_texts) = properties(&format!("menu{suffix}.properties")) else {
                return;
            };
            let english = properties("menu.properties").unwrap();
            for &key in MENU_KEYS {
                // a key the language does not translate has the English text
                let expected = menu_texts.get(key).or_else(|| english.get(key));
                assert_eq!(menu(language, key), expected.map(String::as_str), "{key}");
            }
            // `not` has no text: `getMenu` gives the key back
            assert!(!menu_texts.contains_key("not"));
            let commands = properties(&format!("command{suffix}.properties")).unwrap();
            for name in [
                "AreCollinear",
                "AreConcurrent",
                "AreConcyclic",
                "AreCongruent",
                "AreEqual",
                "AreParallel",
                "ArePerpendicular",
            ] {
                let expected = commands.get(name).map_or(name, String::as_str);
                assert_eq!(command(language, name), expected, "{name}");
            }
        }
    }

    #[test]
    fn indices_are_subscripts() {
        let sub = |s: &str| format!("<sub><font size=\"-1\">{s}</font></sub>");
        assert_eq!(indices_to_html("A"), "A");
        assert_eq!(indices_to_html("A_1"), format!("A{}", sub("1")));
        assert_eq!(indices_to_html("B_{12}"), format!("B{}", sub("12")));
        assert_eq!(indices_to_html("x_12"), format!("x{}2", sub("1")));
        assert_eq!(indices_to_html("α_{a}b"), format!("&#945;{}b", sub("a")));
        // an index at the end has nothing to hold
        assert_eq!(indices_to_html("A_"), "A<sub><font size=\"-1\">");
    }

    #[test]
    fn command_names_follow_the_language() {
        assert_eq!(command(Language::English, "AreEqual"), "AreEqual");
        assert_eq!(command(Language::Polish, "AreEqual"), "SąRówne");
        assert_eq!(command(Language::Polish, "Prove"), "Prove");
    }
}
