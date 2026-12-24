mod xml;

use super::{failure, ExportError};
use crate::archive::{self, MAX_XML_BYTES, MAX_ZIP_ENTRIES};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

#[derive(Clone, Copy)]
struct Entry {
    index: usize,
    size: u64,
    crc: u32,
}

impl Entry {
    fn same_data(self, other: Self) -> bool {
        (self.size, self.crc) == (other.size, other.crc)
    }
}

/// What became of an object the import read from the original document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The object has this label now, or had it when it was deleted.
    Kept(String),
    /// The object went, and its readers read the one with this label.
    Replaced(String),
    /// The object is an output that has no label while it is undefined, and
    /// another object took this one, which it gets back when it returns.
    Freed(String),
    /// The object was deleted.
    Gone,
}

impl Origin {
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Kept(label) | Self::Replaced(label) => Some(label),
            Self::Freed(_) | Self::Gone => None,
        }
    }
}

/// The objects the import read, by their labels in the original document.
pub type Origins = BTreeMap<String, Origin>;

/// Refuses an original document that the import reads, but that takes no
/// change from [`preserve_native_file`].
pub fn check_native_file(original: &[u8]) -> Result<(), ExportError> {
    if archive::is_zip(original) {
        let mut source = ZipArchive::new(Cursor::new(original)).map_err(error)?;
        for (name, entry) in entries(&mut source)? {
            if is_xml_metadata(&name) {
                metadata_xml(&mut source, entry)
                    .and_then(|xml| xml::check_root(&xml, empty_metadata(&name)))
                    .map_err(|e| failure(format!("{name}: {e}")))?;
            }
        }
    }
    xml::check(&archive::extract_xml(original).map_err(error)?)
}

/// Applies the changes between two exports to the original native document.
/// Untouched XML and archive entries retain the data that the import dropped.
/// `origins` tells a renamed object from a deleted one.
pub fn preserve_native_file(
    original: &[u8],
    baseline: &[u8],
    edited: &[u8],
    origins: &Origins,
) -> Result<Vec<u8>, ExportError> {
    let source_xml = archive::extract_xml(original).map_err(error)?;
    let base_xml = archive::extract_xml(baseline).map_err(error)?;
    let edited_xml = archive::extract_xml(edited).map_err(error)?;
    let mut baseline = ZipArchive::new(Cursor::new(baseline)).map_err(error)?;
    let mut edited = ZipArchive::new(Cursor::new(edited)).map_err(error)?;
    let base_entries = entries(&mut baseline)?;
    let edit_entries = entries(&mut edited)?;
    let mut source = archive::is_zip(original)
        .then(|| ZipArchive::new(Cursor::new(original)).map_err(error))
        .transpose()?;
    let source_entries = source
        .as_mut()
        .map(entries)
        .transpose()?
        .unwrap_or_default();

    let (names, remapped) = archive_names(&source_entries, &base_entries, &edit_entries);
    if names.len() + remapped.len() > MAX_ZIP_ENTRIES {
        return Err(failure("construction exceeds the import archive limit"));
    }
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    if let Some(source) = &source {
        output
            .set_raw_comment(source.comment().into())
            .map_err(error)?;
    }
    let relocated_xml = xml::rename_assets(&edited_xml, &remapped)?;
    let main = xml::merge(
        &source_xml,
        &base_xml,
        relocated_xml.as_deref().unwrap_or(&edited_xml),
        origins,
    )?;
    write_entry(&mut output, archive::XML_FILE, &main)?;
    for name in names {
        if name == archive::XML_FILE {
            continue;
        }
        let base = base_entries.get(name).copied();
        let change = edit_entries.get(name).copied();
        let original = source_entries.get(name).copied();
        let tools = name == crate::tools::FILE;
        if same_entry(base, change) && !(tools && !remapped.is_empty()) {
            if let (Some(file), Some(source)) = (original, &mut source) {
                copy_entry(&mut output, source, file)?;
            } else if let Some(new) = change.filter(|_| name.starts_with("images/geokernel-")) {
                copy_entry(&mut output, &mut edited, new)?;
            }
            continue;
        }
        match (original, change, &mut source) {
            (Some(old), Some(new), Some(source)) if remapped.contains_key(name) => {
                copy_entry(&mut output, source, old)?;
                let file = edited.by_index_raw(new.index).map_err(error)?;
                output
                    .raw_copy_file_rename(file, &remapped[name])
                    .map_err(error)?;
            }
            (Some(old), Some(new), Some(source)) if is_xml_metadata(name) => {
                let original = metadata_xml(source, old)?;
                let baseline = base
                    .map(|entry| metadata_xml(&mut baseline, entry))
                    .transpose()?;
                let edited = metadata_xml(&mut edited, new)?;
                let relocated = tools
                    .then(|| xml::rename_assets(&edited, &remapped))
                    .transpose()?
                    .flatten();
                let baseline = baseline.as_deref().unwrap_or(empty_metadata(name));
                let merged = xml::merge(
                    &original,
                    baseline,
                    relocated.as_deref().unwrap_or(&edited),
                    &Origins::new(),
                )?;
                write_entry(&mut output, name, &merged)?;
            }
            (_, Some(new), _) if tools && !remapped.is_empty() => {
                let edited = metadata_xml(&mut edited, new)?;
                let relocated = xml::rename_assets(&edited, &remapped)?;
                write_entry(&mut output, name, relocated.as_deref().unwrap_or(&edited))?;
            }
            // The reference writes the pictures before the thumbnail and
            // skips an entry whose name is taken (`writeImageToZip`).
            (Some(old), Some(_), Some(source))
                if name == archive::THUMBNAIL_FILE && names_picture(&main, name)? =>
            {
                copy_entry(&mut output, source, old)?;
            }
            (_, Some(new), _) => copy_entry(&mut output, &mut edited, new)?,
            (Some(old), None, Some(source)) => copy_entry(&mut output, source, old)?,
            _ => {}
        }
    }
    output.finish().map(Cursor::into_inner).map_err(error)
}

/// Whether an object of the document shows the picture `name`.
fn names_picture(xml: &str, name: &str) -> Result<bool, ExportError> {
    let other = BTreeMap::from([(name, String::new())]);
    Ok(xml::rename_assets(xml, &other)?.is_some())
}

fn archive_names<'a>(
    source: &'a BTreeMap<String, Entry>,
    baseline: &BTreeMap<String, Entry>,
    edited: &'a BTreeMap<String, Entry>,
) -> (BTreeSet<&'a str>, BTreeMap<&'a str, String>) {
    let names = source
        .keys()
        .chain(edited.keys())
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let mut renamed = BTreeMap::new();
    let mut sequence = 1;
    for (name, &entry) in edited {
        if matches!(
            name.as_str(),
            archive::XML_FILE | archive::THUMBNAIL_FILE | archive::JAVASCRIPT_FILE
        ) || is_xml_metadata(name)
            || baseline.get(name).is_some_and(|old| old.same_data(entry))
            || source.get(name).is_none_or(|old| old.same_data(entry))
        {
            continue;
        }
        let leaf = name.rsplit('/').next().unwrap_or(name);
        let path = loop {
            let path = format!("geokernel-assets/{sequence}/{leaf}");
            sequence += 1;
            if !names.contains(path.as_str()) {
                break path;
            }
        };
        renamed.insert(name.as_str(), path);
    }
    (names, renamed)
}

fn entries(source: &mut Archive<'_>) -> Result<BTreeMap<String, Entry>, ExportError> {
    if source.len() > MAX_ZIP_ENTRIES {
        return Err(failure("construction exceeds the import archive limit"));
    }
    let mut entries = BTreeMap::new();
    for index in 0..source.len() {
        let file = source.by_index_raw(index).map_err(error)?;
        let name = std::str::from_utf8(file.name_raw()).map_err(error)?;
        let entry = Entry {
            index,
            size: file.size(),
            crc: file.crc32(),
        };
        if file.encrypted() || entries.insert(name.to_owned(), entry).is_some() {
            return Err(failure(format!("cannot retain archive entry `{name}`")));
        }
    }
    Ok(entries)
}

fn same_entry(a: Option<Entry>, b: Option<Entry>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.same_data(b),
        (None, None) => true,
        _ => false,
    }
}

fn is_xml_metadata(name: &str) -> bool {
    matches!(
        name,
        crate::defaults::FILE | crate::spreadsheet::METADATA_FILE | crate::tools::FILE
    )
}

/// The metadata entry `name` with nothing in it.
fn empty_metadata(name: &str) -> &'static str {
    match name {
        crate::spreadsheet::METADATA_FILE => "<spreadsheetView/>",
        _ => "<geogebra/>",
    }
}

fn metadata_xml(source: &mut Archive<'_>, entry: Entry) -> Result<String, ExportError> {
    let mut file = source.by_index(entry.index).map_err(error)?;
    let mut xml = String::new();
    (&mut file)
        .take(MAX_XML_BYTES + 1)
        .read_to_string(&mut xml)
        .map_err(error)?;
    if xml.len() as u64 > MAX_XML_BYTES {
        return Err(failure("edited metadata exceeds the import XML limit"));
    }
    Ok(xml)
}

fn copy_entry(
    output: &mut ZipWriter<Cursor<Vec<u8>>>,
    source: &mut Archive<'_>,
    entry: Entry,
) -> Result<(), ExportError> {
    let file = source.by_index_raw(entry.index).map_err(error)?;
    output.raw_copy_file(file).map_err(error)
}

fn write_entry(
    output: &mut ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    text: &str,
) -> Result<(), ExportError> {
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    output.start_file(name, options).map_err(error)?;
    output.write_all(text.as_bytes()).map_err(error)
}

fn error(e: impl std::fmt::Display) -> ExportError {
    failure(format!("native file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(xml: &str, extra: Option<(&str, &str)>) -> Vec<u8> {
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        write_entry(&mut output, archive::XML_FILE, xml).unwrap();
        if let Some((name, data)) = extra {
            write_entry(&mut output, name, data).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    fn merged(source: &str, base: &str, edit: &str, origins: &[(&str, Origin)]) -> String {
        let origins = origins
            .iter()
            .map(|(label, origin)| ((*label).to_owned(), origin.clone()))
            .collect();
        let saved = preserve_native_file(
            source.as_bytes(),
            &file(base, None),
            &file(edit, None),
            &origins,
        )
        .unwrap();
        archive::extract_xml(&saved).unwrap().into_owned()
    }

    fn kept(label: &str) -> Origin {
        Origin::Kept(label.to_owned())
    }

    #[test]
    fn keeps_opaque_archive_entries_and_attributes_when_editing() {
        let source = r#"<geogebra format="5.0"><construction title="native">
            <element label="A" type="point" extension="native">
              <coords x="1" y="2" z="1" extra="kept"/><extension val="kept"/>
            </element>
            <element label="P" type="point3d"><coords x="1" y="2" z="3" w="1"/></element>
            </construction></geogebra>"#;
        let base = r#"<geogebra format="5.0"><construction title="">
            <element label="A" type="point"><coords x="1" y="2" z="1"/></element>
            </construction></geogebra>"#;
        let edit = base.replace(r#"x="1""#, r#"x="3""#);
        let source = file(source, Some(("asset.bin", "opaque contents")));
        let merged = preserve_native_file(
            &source,
            &file(base, None),
            &file(&edit, None),
            &Origins::new(),
        )
        .unwrap();
        let xml = archive::extract_xml(&merged).unwrap();
        assert!(xml.contains(r#"<construction title="native">"#));
        assert!(xml.contains(r#"extension="native""#));
        assert!(xml.contains(r#"<coords x="3" y="2" z="1" extra="kept"/>"#));
        assert!(xml.contains(r#"<extension val="kept"/>"#));
        assert!(xml.contains(r#"<element label="P" type="point3d">"#));
        let mut zip = ZipArchive::new(Cursor::new(&merged)).unwrap();
        let mut data = String::new();
        zip.by_name("asset.bin")
            .unwrap()
            .read_to_string(&mut data)
            .unwrap();
        assert_eq!(data, "opaque contents");
    }
    #[test]
    fn saves_a_new_label_that_was_used_by_a_retained_object() {
        let source = r#"<geogebra><construction>
            <element label="P" type="point3d"><coords x="1" y="2" z="3" w="1"/></element>
            <command name="NativeCommand"><input a0="P" a1="Distance(P, (0,0))"/>
                <output a0="n"/>
            </command>
            <element label="n" type="numeric"/>
        </construction></geogebra>"#;
        let base = "<geogebra><construction/></geogebra>";
        let edit = r#"<geogebra><construction>
            <element label="P" type="point"><coords x="4" y="5" z="1"/></element>
        </construction></geogebra>"#;
        let xml = merged(source, base, edit, &[]);
        assert!(xml.contains(r#"<element label="P" type="point">"#));
        assert!(xml.contains(r#"<element label="Native_{1}" type="point3d">"#));
        assert!(xml.contains(r#"<input a0="Native_{1}" a1="Distance(Native_{1}, (0,0))"/>"#));
        assert!(xml.contains(r#"<element label="n" type="numeric"/>"#));
    }

    #[test]
    fn moves_known_definitions_and_keeps_a_retained_command_after_its_input() {
        let source = r#"<geogebra><construction>
            <element label="A" type="point"/>
            <!-- keep the native command and its styling -->
            <command name="NativeCommand"><input a0="A"/><output a0="P"/></command>
            <element label="P" type="point3d"/>
            <element label="B" type="point"/>
        </construction></geogebra>"#;
        let base = r#"<geogebra><construction>
            <element label="A" type="point"/><element label="B" type="point"/>
        </construction></geogebra>"#;
        let edit = r#"<geogebra><construction>
            <element label="B" type="point"/><element label="A" type="point"/>
        </construction></geogebra>"#;
        let xml = merged(source, base, edit, &[]);
        let b = xml.find(r#"label="B""#).unwrap();
        let a = xml.find(r#"label="A""#).unwrap();
        let command = xml.find(r#"name="NativeCommand""#).unwrap();
        let output = xml.find(r#"label="P""#).unwrap();
        assert!(b < a && a < command && command < output, "{xml}");
        assert!(xml.contains("<!-- keep the native command and its styling -->"));
    }

    #[test]
    fn removes_the_native_descendants_of_a_deleted_input() {
        let source = r#"<geogebra><construction>
            <element label="A" type="point"/>
            <command name="NativeCommand"><input a0="A"/><output a0="P" a1="Q"/></command>
            <element label="P" type="point3d"/>
            <element label="Q" type="point3d"/>
            <expression label="Q2" exp="Q + (1, 0, 0)"/>
            <element label="Q2" type="point3d"/>
            <command name="OtherNativeCommand"><input a0="Q2"/><output a0="R"/></command>
            <element label="R" type="point3d"/>
            <element label="Z" type="point3d"/>
        </construction></geogebra>"#;
        let base = r#"<geogebra><construction>
            <element label="A" type="point"/>
        </construction></geogebra>"#;
        let edit = "<geogebra><construction/></geogebra>";
        let xml = merged(source, base, edit, &[]);
        assert!(xml.contains(r#"<element label="Z" type="point3d"/>"#));
        assert!(!xml.contains("NativeCommand"), "{xml}");
        assert_eq!(xml.matches("<element").count(), 1, "{xml}");
    }

    /// Two points, and a native command that reads both in an argument our
    /// lexer refuses.
    const TWO_INPUTS: &str = r#"<geogebra><construction>
            <element label="A" native="first" type="point"/>
            <element label="B" native="second" type="point"/>
            <command name="NativeCommand"><input a0="A" a1="B ⌘ A" a2="&quot;A&quot;"/><output a0="P"/></command>
            <element label="P" type="point3d"><condition showObject="B"/></element>
        </construction></geogebra>"#;
    const TWO_POINTS: &str = r#"<geogebra><construction>
            <element label="A" type="point"/><element label="B" type="point"/>
        </construction></geogebra>"#;

    #[test]
    fn a_renamed_input_keeps_the_native_objects_that_read_it() {
        let edit = TWO_POINTS.replace(r#"label="A""#, r#"label="Start""#);
        let origins = [("A", kept("Start")), ("B", kept("B"))];
        let xml = merged(TWO_INPUTS, TWO_POINTS, &edit, &origins);
        assert!(
            xml.contains(r#"<input a0="Start" a1="B ⌘ Start" a2="&quot;A&quot;"/>"#),
            "{xml}"
        );
        assert!(xml.contains(r#"label="Start" native="first""#), "{xml}");
        assert!(xml.contains(r#"<element label="P" type="point3d">"#));
        assert_eq!(xml.matches("<element").count(), 3, "{xml}");
    }

    #[test]
    fn renaming_keeps_cell_markers_ranges_and_control_characters() {
        let source = r#"<geogebra><construction>
            <element label="A1" type="point"/>
            <command name="NativeCommand"><input a0="$A$1 + A$1 + $A1" a1="A1:B3" a2="&quot;&#xb;&apos;&quot; + A1"/><output a0="P"/></command>
            <element label="P" type="point3d"><incrementY val="x(A1)"/><slider max="x(A1)" min="0"/></element>
            <group l0="A1" l1="P"/>
        </construction></geogebra>"#;
        let base = r#"<geogebra><construction>
            <element label="A1" type="point"/>
        </construction></geogebra>"#;
        let save = |label: &str| {
            let edit = base.replace("A1", label);
            merged(source, base, &edit, &[("A1", kept(label))])
        };
        let xml = save("C12");
        assert!(
            xml.contains(
                r#"<input a0="$C$12 + C$12 + $C12" a1="A1:B3" a2="&quot;&#11;'&quot; + C12"/>"#
            ),
            "{xml}"
        );
        assert!(xml.contains(r#"<incrementY val="x(C12)"/><slider max="x(C12)" min="0"/>"#));
        assert!(xml.contains(r#"<group l0="C12" l1="P"/>"#));
        let xml = save("Start");
        assert!(
            xml.contains(r#"a0="Start + Start + Start" a1="A1:B3""#),
            "{xml}"
        );
        // A deleted cell takes its readers along, but not those of a range.
        let ranged = source
            .replace("$A$1 + A$1 + $A1", "1")
            .replace(" + A1\"/>", "\"/>");
        for (source, commands) in [(source, 0), (ranged.as_str(), 1)] {
            let edit = "<geogebra><construction/></geogebra>";
            let xml = merged(source, base, edit, &[("A1", Origin::Gone)]);
            assert_eq!(xml.matches("NativeCommand").count(), commands, "{xml}");
        }
    }

    #[test]
    fn renaming_reads_the_text_of_a_native_argument_as_the_reference_writes_it() {
        let source = |argument: &str| {
            format!(
                r#"<geogebra><construction>
            <element label="E" type="point"/>
            <command name="NativeCommand"><input a0="{argument}"/><output a0="P"/></command>
            <element label="P" type="point3d"/>
        </construction></geogebra>"#
            )
        };
        let base = r#"<geogebra><construction>
            <element label="E" type="point"/>
        </construction></geogebra>"#;
        let deleted = "<geogebra><construction/></geogebra>";
        for (argument, renamed) in [
            ("1.0E-7", None),
            ("1E-7 Distance[E, A]", Some("1E-7 Distance[F, A]")),
            ("2E Distance[A, B]", Some("2F Distance[A, B]")),
            ("E'(2) + E''(x)", Some("F'(2) + F''(x)")),
            ("Sequence[E^(2), E, 1, 5]", None),
            ("Sequence[k, k, 1, E]", Some("Sequence[k, k, 1, F]")),
            ("Element[E_{1}, 2]", None),
            ("&quot;E [&quot; + E[1]", Some("&quot;E [&quot; + F[1]")),
        ] {
            let edit = base.replace(r#"label="E""#, r#"label="F""#);
            let xml = merged(&source(argument), base, &edit, &[("E", kept("F"))]);
            let expected = format!(r#"<input a0="{}"/>"#, renamed.unwrap_or(argument));
            assert!(xml.contains(&expected), "{expected} in {xml}");
            let xml = merged(&source(argument), base, deleted, &[("E", Origin::Gone)]);
            assert_eq!(
                xml.contains("NativeCommand"),
                renamed.is_none(),
                "{argument}"
            );
        }
        // The new name would be the variable of the sequence.
        let result = preserve_native_file(
            source("Sequence[E k, k, 1, 5]").as_bytes(),
            &file(base, None),
            &file(&base.replace(r#"label="E""#, r#"label="k""#), None),
            &Origins::from([("E".to_owned(), kept("k"))]),
        );
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("`k` is a variable"));
    }

    #[test]
    fn the_arguments_of_a_command_keep_their_order() {
        let inputs = |first: &str, last: &str| {
            let middle: String = (1..11).map(|i| format!(r#" a{i}="B""#)).collect();
            format!(r#"<input a0="{first}"{middle} a11="{last}"/>"#)
        };
        let document = |name: &str, label: &str, last: &str| {
            format!(
                r#"<geogebra><construction>
            <element label="{label}" type="point"/><element label="B" type="point"/>
            <command name="{name}">{}<output a0="p"/></command>
        </construction></geogebra>"#,
                inputs(label, last)
            )
        };
        let base = r#"<geogebra><construction>
            <element label="A" type="point"/><element label="B" type="point"/>
        </construction></geogebra>"#;
        let origins = [("A", kept("Start")), ("B", kept("B"))];
        let xml = merged(
            &document("NativeCommand", "A", "'"),
            base,
            &base.replace(r#""A""#, r#""Start""#),
            &origins,
        );
        assert!(xml.contains(&inputs("Start", "'")), "{xml}");
        // A known command whose last argument the editor changed.
        let xml = merged(
            &document("Polygon", "A", "A"),
            &document("Polygon", "A", "A"),
            &document("Polygon", "Start", "B"),
            &origins,
        );
        assert!(xml.contains(&inputs("Start", "B")), "{xml}");
    }

    #[test]
    fn a_new_name_for_an_output_the_original_leaves_unnamed_is_written() {
        let document = |slot: &str, side: &str| {
            format!(
                r#"<geogebra><construction>
            <element label="A" type="point"/>
            <command name="Polygon"><input a0="A" a1="A" a2="4"/><output a0="p" a1="{slot}"/></command>
            <element label="p" type="polygon"/>{side}
        </construction></geogebra>"#
            )
        };
        let element = |label: &str| format!(r#"<element label="{label}" type="segment"/>"#);
        let origins = [("A", kept("A")), ("p", kept("p")), ("f", kept("side"))];
        let xml = merged(
            &document("", ""),
            &document("f", &element("f")),
            &document("side", &element("side")),
            &origins,
        );
        assert!(xml.contains(r#"<output a0="p" a1="side"/>"#), "{xml}");
        assert!(xml.contains(&element("side")), "{xml}");
    }

    #[test]
    fn a_native_command_moves_after_a_later_object_its_input_was_dropped_on() {
        let source = r#"<geogebra><construction>
            <element label="A" type="point"/>
            <command name="NativeCommand"><input a0="A"/><output a0="P"/></command>
            <element label="P" type="point3d"/>
            <element label="B" type="point"/>
        </construction></geogebra>"#;
        let base = r#"<geogebra><construction>
            <element label="A" type="point"/><element label="B" type="point"/>
        </construction></geogebra>"#;
        let edit = r#"<geogebra><construction>
            <element label="B" type="point"/>
        </construction></geogebra>"#;
        let origins = [("A", Origin::Replaced("B".to_owned())), ("B", kept("B"))];
        let xml = merged(source, base, edit, &origins);
        let at = |text: &str| xml.find(text).unwrap_or_else(|| panic!("{text} in {xml}"));
        assert!(at(r#"label="B""#) < at(r#"<input a0="B"/>"#), "{xml}");
        assert!(at(r#"<input a0="B"/>"#) < at(r#"label="P""#), "{xml}");
    }

    #[test]
    fn a_primed_label_is_an_object_of_its_own() {
        let base = r#"<geogebra><construction>
            <element label="X" type="point"/><element label="A'" type="point"/>
        </construction></geogebra>"#;
        let source = base.replace(
            "</construction>",
            r#"<command name="First"><input a0="X"/><output a0="A"/></command>
            <element label="A" type="point3d"/>
            <command name="Second"><input a0="A'"/><output a0="Q"/></command>
            <element label="Q" type="point3d"/></construction>"#,
        );
        let edit = base.replace(r#"<element label="X" type="point"/>"#, "");
        let origins = [("X", Origin::Gone), ("A'", kept("A'"))];
        let xml = merged(&source, base, &edit, &origins);
        assert!(!xml.contains("First"), "{xml}");
        assert!(
            xml.contains(r#"<command name="Second"><input a0="A'"/>"#),
            "{xml}"
        );
    }

    #[test]
    fn a_variable_of_a_native_command_is_no_object() {
        let base = r#"<geogebra><construction>
            <element label="a" type="numeric"/><element label="k" type="numeric"/>
        </construction></geogebra>"#;
        let arguments = r#"<input a0="NoSuch[a, k]" a1="k" a2="1" a3="5"/>"#;
        let document = |command: &str| base.replace("</construction>", command);
        let source = document(&format!(
            r#"<command name="Sequence">{arguments}<output a0="L"/></command></construction>"#
        ));
        let without = |label: &str| {
            base.replace(&format!(r#"<element label="{label}" type="numeric"/>"#), "")
        };
        // The slider `k` goes, or takes another name: the variable stays.
        let origins = [("a", kept("a")), ("k", Origin::Gone)];
        let xml = merged(&source, base, &without("k"), &origins);
        assert!(xml.contains(arguments), "{xml}");
        let origins = [("a", kept("a")), ("k", kept("m"))];
        let xml = merged(&source, base, &base.replace(r#""k""#, r#""m""#), &origins);
        assert!(xml.contains(arguments), "{xml}");
        // The slider `a` cannot be read under the name of the variable.
        let result = preserve_native_file(
            source.as_bytes(),
            &file(base, None),
            &file(&without("k").replace(r#""a""#, r#""k""#), None),
            &Origins::from([("a".to_owned(), kept("k")), ("k".to_owned(), Origin::Gone)]),
        );
        let error = result.unwrap_err().to_string();
        assert!(
            error.contains("`k` is a variable in `NoSuch[a, k]`"),
            "{error}"
        );
        // The equation `f(a) = x` reads `a`.
        let source = document(
            r#"<command name="NoSuch"><input a0="f(a) = x"/><output a0="L"/></command></construction>"#,
        );
        let origins = [("a", Origin::Gone), ("k", kept("k"))];
        let xml = merged(&source, base, &without("a"), &origins);
        assert!(!xml.contains("NoSuch"), "{xml}");
    }

    #[test]
    fn the_parameters_of_a_curve_in_space_are_no_objects() {
        let base = r#"<geogebra><construction>
            <element label="a" type="numeric"/><element label="t" type="numeric"/>
        </construction></geogebra>"#;
        for (name, arguments) in [
            (
                "Curve",
                r#"<input a0="t" a1="a t" a2="1" a3="t" a4="0" a5="1"/>"#,
            ),
            (
                "Surface",
                r#"<input a0="(t, u, a)" a1="t" a2="0" a3="1" a4="u" a5="0" a6="1"/>"#,
            ),
            (
                "Surface",
                r#"<input a0="t" a1="u" a2="a t" a3="t" a4="0" a5="1" a6="u" a7="0" a8="1"/>"#,
            ),
        ] {
            let command = format!(
                r#"<command name="{name}">{arguments}<output a0="c"/></command></construction>"#
            );
            let source = base.replace("</construction>", &command);
            let edit = base.replace(r#"<element label="t" type="numeric"/>"#, "");
            let origins = [("a", kept("a")), ("t", Origin::Gone)];
            let xml = merged(&source, base, &edit, &origins);
            assert!(xml.contains(arguments), "{xml}");
            let result = preserve_native_file(
                source.as_bytes(),
                &file(base, None),
                &file(&edit.replace(r#""a""#, r#""t""#), None),
                &Origins::from([("a".to_owned(), kept("t")), ("t".to_owned(), Origin::Gone)]),
            );
            assert!(result
                .unwrap_err()
                .to_string()
                .contains("`t` is a variable"));
        }
    }

    #[test]
    fn a_deleted_definition_does_not_refuse_a_name_it_binds() {
        let base = r#"<geogebra><construction>
            <element label="a" type="numeric"/>
            <expression label="g" exp="g(k) = a k"/><element label="g" type="function"/>
        </construction></geogebra>"#;
        let source = base.replace(
            "</construction>",
            r#"<element label="P" type="point3d"/></construction>"#,
        );
        let edit = r#"<geogebra><construction>
            <element label="k" type="numeric"/>
        </construction></geogebra>"#;
        let origins = [("a", kept("k")), ("g", Origin::Gone)];
        let xml = merged(&source, base, edit, &origins);
        assert!(
            xml.contains(r#"<element label="k" type="numeric"/>"#),
            "{xml}"
        );
        assert!(!xml.contains("g(k)") && !xml.contains("Captured"), "{xml}");
    }

    #[test]
    fn a_label_of_an_unnamed_output_can_go_to_another_object() {
        let document = |slot: &str, objects: &str| {
            format!(
                r#"<geogebra><construction>
            <command name="Polygon"><input a0="4"/><output a0="p" a1="{slot}"/></command>
            {objects}
        </construction></geogebra>"#
            )
        };
        let element = |label: &str, size: u8| {
            format!(r#"<element label="{label}" type="point"><pointSize val="{size}"/></element>"#)
        };
        let xml = merged(
            &document("", &element("Z", 3)),
            &document("B", &(element("B", 5) + &element("Z", 3))),
            &document("S", &(element("S", 5) + &element("B", 5))),
            &[("p", kept("p")), ("B", kept("S")), ("Z", kept("B"))],
        );
        assert!(xml.contains(&element("B", 5)), "{xml}");
        assert!(xml.contains(&element("S", 5)), "{xml}");
        assert!(xml.contains(r#"<output a0="p" a1="S"/>"#), "{xml}");
    }

    #[test]
    fn a_local_variable_does_not_reorder_the_construction() {
        let native =
            r#"<expression label="q" exp="q: NoSuch[1]"/><element label="q" type="conic"/>"#;
        let source = format!(
            r#"<geogebra><construction>
            <element label="A" type="point"/>
            {native}
            <command name="Sum"><input a0="k^2" a1="k" a2="1" a3="5"/><output a0="s"/></command>
            <element label="s" type="numeric"/>
            <element label="k" type="numeric"/>
        </construction></geogebra>"#
        );
        let base = source.replace(native, "");
        let moved = |xml: &str| xml.replace(r#""A" type="point""#, r#""A" type="point" x="1""#);
        let origins = ["A", "s", "k"].map(|label| (label, kept(label)));
        let xml = merged(&source, &base, &moved(&base), &origins);
        assert_eq!(xml, moved(&source));
    }

    #[test]
    fn a_long_native_argument_stays_within_the_import_limits() {
        let base = r#"<geogebra><construction>
            <element label="a" type="numeric"/>
        </construction></geogebra>"#;
        let edit = base.replace(r#""a""#, r#""start""#);
        let origins = Origins::from([("a".to_owned(), kept("start"))]);
        let save = |argument: &str| {
            let command = format!(
                r#"<command name="NoSuch"><input a0="{argument}"/><output a0="P"/></command></construction>"#
            );
            let source = base.replace("</construction>", &command);
            preserve_native_file(
                source.as_bytes(),
                &file(base, None),
                &file(&edit, None),
                &origins,
            )
        };
        // Many variables of one command, many commands with variables, and
        // an argument that would be too long to read back.
        assert!(save(&format!("Iteration({})", vec!["a"; 60_000].join(","))).is_ok());
        assert!(save(&"Sequence(k,k,1,a)+".repeat(20_000)).is_ok());
        let error = save(&vec!["a"; 300_000].join("+")).unwrap_err();
        assert!(error.to_string().contains("exceeds the import size limit"));
    }

    #[test]
    fn inputs_that_swapped_their_labels_keep_their_own_readers() {
        let edit = r#"<geogebra><construction>
            <element label="B" type="point"/><element label="A" type="point"/>
        </construction></geogebra>"#;
        let origins = [("A", kept("B")), ("B", kept("A"))];
        let xml = merged(TWO_INPUTS, TWO_POINTS, edit, &origins);
        assert!(xml.contains(r#"<input a0="B" a1="A ⌘ B" a2="&quot;A&quot;"/>"#));
        assert!(xml.contains(r#"<condition showObject="A"/>"#));
        assert!(xml.contains(r#"label="B" native="first""#), "{xml}");
        assert!(xml.contains(r#"label="A" native="second""#), "{xml}");
    }

    #[test]
    fn a_label_taken_from_a_deleted_input_does_not_bring_its_readers_back() {
        let edit = r#"<geogebra><construction>
            <element label="A" type="point"/>
        </construction></geogebra>"#;
        let origins = [("A", Origin::Gone), ("B", kept("A"))];
        let xml = merged(TWO_INPUTS, TWO_POINTS, edit, &origins);
        assert!(!xml.contains("NativeCommand"), "{xml}");
        assert!(xml.contains(r#"label="A" native="second""#), "{xml}");
        assert_eq!(xml.matches("<element").count(), 1, "{xml}");
    }

    #[test]
    fn a_renamed_input_makes_way_for_nothing_but_a_native_object() {
        // `P` is free for the editor, which cannot show the native object.
        let edit = TWO_POINTS.replace(r#"label="A""#, r#"label="P""#);
        let origins = [("A", kept("P")), ("B", kept("B"))];
        let xml = merged(TWO_INPUTS, TWO_POINTS, &edit, &origins);
        assert!(xml.contains(r#"<input a0="P" a1="B ⌘ P" a2="&quot;A&quot;"/>"#));
        assert!(xml.contains(r#"<output a0="Native_{1}"/>"#), "{xml}");
        assert!(xml.contains(r#"<element label="Native_{1}" type="point3d">"#));
        // The renamed input goes, the native object that had its label too.
        let origins = [("A", kept("P")), ("B", kept("B"))];
        let edit = r#"<geogebra><construction>
            <element label="B" type="point"/>
        </construction></geogebra>"#;
        let xml = merged(TWO_INPUTS, TWO_POINTS, edit, &origins);
        assert_eq!(xml.matches("<element").count(), 1, "{xml}");
        assert!(!xml.contains("NativeCommand"), "{xml}");
    }

    #[test]
    fn readers_of_a_replaced_input_follow_the_new_one() {
        let edit = r#"<geogebra><construction>
            <element label="B" type="point"/><element label="New" type="point"/>
        </construction></geogebra>"#;
        let origins = [("A", Origin::Replaced("New".to_owned())), ("B", kept("B"))];
        let xml = merged(TWO_INPUTS, TWO_POINTS, edit, &origins);
        let added = xml.find(r#"label="New""#).unwrap();
        let reader = xml
            .find(r#"<input a0="New" a1="B ⌘ New" a2="&quot;A&quot;"/>"#)
            .unwrap();
        assert!(added < reader, "{xml}");
        assert!(!xml.contains(r#"native="first""#), "{xml}");
        // The new input is another object of the file.
        let edit = r#"<geogebra><construction>
            <element label="B" type="point"/>
        </construction></geogebra>"#;
        let origins = [("A", Origin::Replaced("B".to_owned())), ("B", kept("B"))];
        let xml = merged(TWO_INPUTS, TWO_POINTS, edit, &origins);
        assert!(xml.contains(r#"<input a0="B" a1="B ⌘ B" a2="&quot;A&quot;"/>"#));
        assert!(xml.contains(r#"label="B" native="second""#), "{xml}");
        assert!(!xml.contains(r#"native="first""#), "{xml}");
    }

    #[test]
    fn a_deleted_input_takes_a_native_command_beyond_the_lexer_along() {
        let edit = r#"<geogebra><construction>
            <element label="A" type="point"/>
        </construction></geogebra>"#;
        let source = TWO_INPUTS.replace(r#"a0="A" a1="B ⌘ A""#, r#"a0="1" a1="B ⌘ 2""#);
        let origins = [("A", kept("A")), ("B", kept("B"))];
        let xml = merged(&source, TWO_POINTS, edit, &origins);
        assert!(!xml.contains("NativeCommand"), "{xml}");
        assert_eq!(xml.matches("<element").count(), 1, "{xml}");
    }

    /// A chart whose `<tags>` hold `tags`, given as key, bar and value.
    fn chart(tags: &[(&str, u32, &str)]) -> String {
        let tags: String = tags
            .iter()
            .map(|(key, bar, value)| {
                format!(r#"<tag key="{key}" barNumber="{bar}" value="{value}"/>"#)
            })
            .collect();
        format!(
            r#"<geogebra><construction><element label="chart" type="numeric"><tags>{tags}</tags>
            </element></construction></geogebra>"#
        )
    }

    #[test]
    fn an_edited_chart_tag_replaces_the_one_of_its_own_bar() {
        // The import drops the picture it cannot find and the empty colour.
        let source = [
            ("barImage", 1, "missing.png"),
            ("barColor", 1, ""),
            ("barColor", 2, "rgba(0,0,255,1.0)"),
            ("barColor", 3, "rgba(0,255,0,1.0)"),
            ("barFillType", 3, "1"),
        ];
        let read = &source[2..];
        let red = "rgba(255,0,0,1.0)";
        let mut edit = read.to_vec();
        edit[1].2 = red;
        let mut expected = source;
        expected[3].2 = red;
        let origins = [("chart", kept("chart"))];
        let xml = merged(&chart(&source), &chart(read), &chart(&edit), &origins);
        assert_eq!(xml, chart(&expected));

        // A removed tag takes no other one along.
        let xml = merged(&chart(&source), &chart(read), &chart(&read[1..]), &origins);
        let expected = [source[0], source[1], source[3], source[4]];
        assert_eq!(xml, chart(&expected));

        // A tag for a bar with an unread one of the same key replaces it.
        let mut edit = vec![("barColor", 1, red)];
        edit.extend(read);
        let mut expected = source;
        expected[1].2 = red;
        let xml = merged(&chart(&source), &chart(read), &chart(&edit), &origins);
        assert_eq!(xml, chart(&expected));
    }

    #[test]
    fn an_edited_chart_picture_replaces_the_last_one_of_its_bar() {
        // The reader keeps the last picture of a bar, and so does the import.
        let source = [
            ("barImage", 2, "shadowed.png"),
            ("barImage", 2, "used.png"),
            ("barFillType", 2, "9"),
        ];
        let read = &source[1..];
        let mut edit = read.to_vec();
        edit[0].2 = "new.png";
        let mut expected = source;
        expected[1].2 = "new.png";
        let origins = [("chart", kept("chart"))];
        let xml = merged(&chart(&source), &chart(read), &chart(&edit), &origins);
        assert_eq!(xml, chart(&expected));

        // A removed picture leaves no older one in its place.
        let xml = merged(&chart(&source), &chart(read), &chart(&read[1..]), &origins);
        assert_eq!(xml, chart(&source[2..]));
    }

    #[test]
    fn remaps_new_picture_references_around_an_existing_archive_entry() {
        let source = r#"<geogebra><construction>
            <element label="P" type="point3d"/>
            <element label="old" type="image"><file name="images/collision.png"/></element>
        </construction></geogebra>"#;
        let base = "<geogebra><construction/></geogebra>";
        let edit = r#"<geogebra><construction>
            <element label="new" type="image"><file name="images/collision.png"/></element>
            <element label="chart" type="numeric"><tag key="barImage" value="images/collision.png"/></element>
            <element label="filled" type="polygon"><objColor image="images/collision.png"/></element>
        </construction></geogebra>"#;
        let name = "images/collision.png";
        let original = file(source, Some((name, "original")));
        let edited = file(edit, Some((name, "edited")));
        let merged =
            preserve_native_file(&original, &file(base, None), &edited, &Origins::new()).unwrap();

        let mut zip = ZipArchive::new(Cursor::new(&merged)).unwrap();
        let mut bytes = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut bytes)
            .unwrap();
        assert_eq!(bytes, "original");
        let updated = "geokernel-assets/1/collision.png";
        bytes.clear();
        zip.by_name(updated)
            .unwrap()
            .read_to_string(&mut bytes)
            .unwrap();
        assert_eq!(bytes, "edited");
        let xml = archive::extract_xml(&merged).unwrap();
        assert_eq!(xml.matches(updated).count(), 3, "{xml}");
        assert_eq!(xml.matches(name).count(), 1, "{xml}");
    }
}
