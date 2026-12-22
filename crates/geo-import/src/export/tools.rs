// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Macro.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/MacroManager.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/io/MyXMLioD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Writing custom tools, in a `.ggb` or on their own in a `.ggt`.

use super::{failure, flag, ExportError, Xml};
use crate::archive;
use crate::tools::{FILE, MAX_BYTES};
use geo_kernel::kernel::tools::Tool;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Write};
use std::sync::Arc;

/// The name of a file of the archive and what is in it.
type Entry = (String, Arc<[u8]>);

/// The names an archive keeps for what is no picture.
const RESERVED: [&str; 5] = [
    archive::XML_FILE,
    archive::JAVASCRIPT_FILE,
    crate::defaults::FILE,
    crate::spreadsheet::METADATA_FILE,
    FILE,
];

/// The entries of the archive that hold `tools`; none without tools. `stored`
/// are the pictures the archive has already.
pub(super) fn entries<'a>(
    tools: &'a [Arc<Tool>],
    stored: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<Vec<Entry>, ExportError> {
    if tools.is_empty() {
        return Ok(Vec::new());
    }
    let (names, icons) = icons(tools, stored);
    let mut entries: Vec<Entry> = icons.into_iter().collect();
    let text = macros_xml(tools, &names)?;
    entries.push((FILE.to_owned(), text.into_bytes().into()));
    Ok(entries)
}

/// The archive name of the icon of every tool and the entries of the icons.
/// Two tools can bring different icons of one name, as every document has
/// its own table of pictures here: then the later one takes a number before
/// the extension (`ImageManagerD.createImage`). The older tool keeps its
/// name wherever it stands, so that a save over the source file writes the
/// icons it did not change as they were.
fn icons<'a>(
    tools: &'a [Arc<Tool>],
    stored: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> (Vec<Cow<'a, str>>, BTreeMap<String, Arc<[u8]>>) {
    let mut names: Vec<Cow<str>> = tools.iter().map(|tool| (*tool.icon).into()).collect();
    let mut taken: HashMap<&str, Option<&[u8]>> = RESERVED.map(|name| (name, None)).into();
    taken.extend(stored.into_iter().map(|(name, bytes)| (name, Some(bytes))));
    let mut order: Vec<usize> = (0..tools.len())
        .filter(|&at| !tools[at].icon.is_empty() && !tools[at].icon_data.is_empty())
        .collect();
    order.sort_by_key(|&at| tools[at].uid);
    let mut entries = BTreeMap::new();
    order.retain(|&at| {
        let tool = &tools[at];
        let known = taken.get(tool.icon.as_str()).copied();
        if known.is_none() {
            taken.insert(&tool.icon, Some(&tool.icon_data));
            entries.insert(tool.icon.clone(), tool.icon_data.clone());
        }
        known.is_some_and(|bytes| bytes != Some(&*tool.icon_data))
    });
    // What is left has a name with other contents. A name without an icon is
    // not free either: its tool would get the picture.
    taken.extend(tools.iter().map(|tool| (tool.icon.as_str(), None)));
    let mut numbers: HashMap<&str, usize> = HashMap::new();
    let mut renamed: HashMap<&[u8], String> = HashMap::new();
    for at in order {
        let tool = &tools[at];
        let name = renamed.entry(&tool.icon_data).or_insert_with(|| {
            let extension = tool.icon.rfind('.').unwrap_or(tool.icon.len());
            let (stem, extension) = tool.icon.split_at(extension);
            let number = numbers.entry(&tool.icon).or_default();
            loop {
                *number += 1;
                let name = format!("{stem}{number}{extension}");
                if !taken.contains_key(name.as_str()) && !entries.contains_key(&name) {
                    entries.insert(name.clone(), tool.icon_data.clone());
                    break name;
                }
            }
        });
        names[at] = name.clone().into();
    }
    (names, entries)
}

/// `MyXMLio.getFullMacroXML` with the archive names of the icons.
fn macros_xml(tools: &[Arc<Tool>], icons: &[Cow<str>]) -> Result<String, ExportError> {
    let mut xml = Xml::default();
    xml.buffer.push_str(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<geogebra format=\"5.0\" app=\"classic\">\n",
    );
    for (tool, icon) in tools.iter().zip(icons) {
        let view = tool.view.map(|view| view.to_string());
        let mut attributes = vec![
            ("cmdName", tool.command.as_str()),
            ("toolName", tool.name.as_str()),
            ("toolHelp", tool.help.as_str()),
            ("iconFile", icon),
            ("showInToolBar", flag(tool.show_in_toolbar)),
            ("copyCaptions", flag(tool.copy_captions)),
        ];
        if let Some(view) = &view {
            attributes.push(("viewId", view));
        }
        xml.open("macro", &attributes)?;
        xml.numbered("macroInput", tool.inputs.iter().map(|i| i.label.as_str()))?;
        xml.numbered("macroOutput", tool.outputs.iter().map(|o| o.label.as_str()))?;
        xml.buffer.push_str(&tool.xml);
        xml.buffer.push('\n');
        xml.close("macro");
        if xml.buffer.len() as u64 > MAX_BYTES {
            return Err(failure("the custom tools exceed the import size limit"));
        }
    }
    xml.buffer.push_str("</geogebra>\n");
    Ok(xml.buffer)
}

/// A file with `tools` alone (`MyXMLioD.writeMacroFile`).
pub fn ggt(tools: &[Arc<Tool>]) -> Result<Vec<u8>, ExportError> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries(tools, [])? {
        zip.start_file(name, options)
            .map_err(|e| failure(e.to_string()))?;
        zip.write_all(&bytes).map_err(|e| failure(e.to_string()))?;
    }
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|e| failure(e.to_string()))
}
