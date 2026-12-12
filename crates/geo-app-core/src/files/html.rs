// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java (loadFromHtml, getAttributeValue, fetchPage)
//   source/shared/common-jre/src/main/java/org/geogebra/common/jre/util/Base64.java (decode)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! A construction in a web page (`AppD.loadFromHtml`): the `ggbBase64`
//! parameter of an applet, or the file its `filename` parameter names.

use std::path::{Path, PathBuf};

/// The most a page may have; a page is read whole.
pub const MAX_PAGE_BYTES: u64 = 64 * 1024 * 1024;

/// Where the construction of a page is.
#[derive(Debug, PartialEq, Eq)]
pub enum Embedded {
    /// The archive itself.
    Archive(Vec<u8>),
    /// A file next to the page.
    File(PathBuf),
}

/// Finds the construction of `page`, a page read from `path`. `None` when
/// the page has none that can be read here; an applet of an online material
/// (`<iframe src=...geogebratube...>`) is not fetched.
pub fn embedded(page: &str, path: &Path) -> Option<Result<Embedded, String>> {
    // `fetchPage` joins the lines without a break
    let page: String = page.split(['\n', '\r']).collect();
    let page = page.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
    let page = page.replace('"', "'");
    let lower = page.to_ascii_lowercase();
    let value = attribute(&page, &lower, "data-param-ggbbase64='")
        .or_else(|| attribute(&page, &lower, "name='ggbbase64' value='"));
    if let Some(value) = value {
        return Some(
            decode(value)
                .ok_or_else(|| "nieprawidłowe dane ggbBase64".to_owned())
                .map(Embedded::Archive),
        );
    }
    let value = attribute(&page, &lower, "data-param-filename='")
        .or_else(|| attribute(&page, &lower, "name='filename' value='"))?;
    let folder = path.parent().unwrap_or(Path::new(""));
    Some(Ok(Embedded::File(folder.join(value))))
}

/// `getAttributeValue`: the value after `name`, quoted or ending at a space
/// or `>`. An empty or unterminated value is none.
fn attribute<'a>(page: &'a str, lower: &str, name: &str) -> Option<&'a str> {
    let (begin, markers): (usize, &[char]) = match lower.find(name) {
        Some(at) => (at + name.len(), &['\'']),
        None => {
            let name = name.replace('\'', "");
            (lower.find(&name)? + name.len(), &[' ', '>'])
        }
    };
    // lowering ASCII keeps the byte offsets
    let rest = &page[begin..];
    let end = rest.find(markers)?;
    (end > 0).then(|| &rest[..end])
}

fn sextet(byte: u8) -> Option<u32> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    } as u32)
}

/// `Base64.decode`: characters outside the alphabet are passed over; the
/// rest, `=` included, comes in groups of four.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let legal: Vec<u8> = text
        .bytes()
        .filter(|&b| b == b'=' || sextet(b).is_some())
        .collect();
    if !legal.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes = Vec::with_capacity(legal.len() / 4 * 3);
    for (at, group) in legal.chunks(4).enumerate() {
        let last = at + 1 == legal.len() / 4;
        let pad = group.iter().rev().take_while(|&&b| b == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut word = 0u32;
        for &b in &group[..4 - pad] {
            word = word << 6 | sextet(b)?;
        }
        word <<= 6 * pad as u32;
        let three = [(word >> 16) as u8, (word >> 8) as u8, word as u8];
        bytes.extend_from_slice(&three[..3 - pad]);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_alphabet_and_the_padding() {
        assert_eq!(decode("UEsDBA==").unwrap(), b"PK\x03\x04");
        assert_eq!(decode("UEsDBBQ=").unwrap(), b"PK\x03\x04\x14");
        assert_eq!(decode("UEsD\nBBQA").unwrap(), b"PK\x03\x04\x14\x00");
        assert_eq!(decode("").unwrap(), b"");
        assert_eq!(decode("UEs"), None);
        assert_eq!(decode("UE==UEsD"), None);
    }

    #[test]
    fn finds_the_parameter_of_an_applet() {
        let page = "<applet>\n<PARAM NAME=\"ggbBase64\"\n VALUE=\"UEsD\nBA==\"></applet>";
        let found = embedded(page, Path::new("/a/page.html")).unwrap();
        assert_eq!(found, Ok(Embedded::Archive(b"PK\x03\x04".to_vec())));
        let article = "<article class='ggb' data-param-ggbBase64=UEsDBA==>";
        let found = embedded(article, Path::new("page.html")).unwrap();
        assert_eq!(found, Ok(Embedded::Archive(b"PK\x03\x04".to_vec())));
    }

    #[test]
    fn a_file_name_is_next_to_the_page() {
        let page = "<article data-param-filename=\"Figure.ggb\"></article>";
        let found = embedded(page, Path::new("/web/page.html")).unwrap();
        assert_eq!(found, Ok(Embedded::File(PathBuf::from("/web/Figure.ggb"))));
    }

    #[test]
    fn a_page_without_a_construction_has_none() {
        assert_eq!(embedded("<p>text</p>", Path::new("p.html")), None);
        // empty or unterminated values are none
        assert_eq!(
            embedded("<x data-param-ggbbase64=''>", Path::new("p.html")),
            None
        );
        assert_eq!(
            embedded("data-param-ggbbase64=UEsD", Path::new("p.html")),
            None
        );
        let bad = embedded("<x data-param-ggbbase64='UEs'>", Path::new("p.html"));
        assert!(matches!(bad, Some(Err(_))));
    }
}
