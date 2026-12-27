//! Reads the construction files saved by GeoGebra (`.ggb`, a zip archive with
//! a `geogebra.xml`, or a bare `geogebra.xml`) into lines of the `geo-kernel`
//! script language, so that every consumer of scripts (the command line, the
//! app with its journal of script lines) can use them unchanged.
//!
//! ```
//! let xml = r#"<geogebra><construction>
//!   <expression label="A" exp="(0, 0)" type="point"/>
//!   <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
//!   <expression label="B" exp="(4, 0)" type="point"/>
//!   <element type="point" label="B"><coords x="4" y="0" z="1"/></element>
//!   <command name="Line"><input a0="A" a1="B"/><output a0="f"/></command>
//!   <element type="line" label="f"><coords x="0" y="1" z="0"/></element>
//! </construction></geogebra>"#;
//! let imported = geo_import::import(xml.as_bytes()).unwrap();
//! assert_eq!(imported.script, ["A = (0, 0)", "B = (4, 0)", "f = Line(A, B)"]);
//! assert!(imported.skipped.is_empty());
//! ```
//!
//! # How it works
//!
//! * [`archive`] finds the XML text in the bytes.
//! * [`xml`] turns the construction into a flat list of items (expressions,
//!   commands, elements) with a pull parser. It reads what GeoGebra's
//!   `MyXMLHandler` reads, nothing else.
//! * [`convert`] walks the items in order and writes one script line per
//!   object that the kernel can build. Every line is run on a scratch
//!   construction, so a command or argument form the kernel does not have is
//!   reported with the kernel's own message and everything that depends on
//!   the object is skipped with it.
//!
//! # Adding support for something new
//!
//! * a new command or argument form of the kernel: nothing to do here, the
//!   line is accepted as soon as the kernel runs it;
//! * a new type of free element (a polygon, a text): one arm in
//!   `convert::Converter::free_object`;
//! * an expression (`<expression exp="a + b">`):
//!   `convert::expression_line` adapts saved syntax for the kernel parser.

pub mod archive;
pub mod bars;
pub mod convert;
pub mod defaults;
pub mod export;
pub mod layout;
pub mod options;
mod properties;
pub use properties::{FileTags, SavedPart, SavedParts, WidgetFont};
pub mod toolbar;
pub mod tools;
pub mod widget_icons;
pub mod xml;

use geo_kernel::kernel::tools::Tools;
use std::fmt;

pub const MAX_CAS_ROWS: usize = 1_000;
pub const MAX_CAS_INPUT_BYTES: usize = 16 * 1024;

/// A CAS cell pair stored by GeoCasCell. These rows are separate from the
/// ordinary construction objects and their script.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedCasRow {
    pub input: String,
    pub output: Option<String>,
    pub as_text: bool,
    pub input_options: CasInputOptions,
    pub output_options: CasOutputOptions,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CasInputOptions {
    pub prefix: Option<String>,
    pub eval: Option<String>,
    pub postfix: Option<String>,
    pub command: Option<String>,
    pub point_list: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CasOutputOptions {
    pub command: Option<String>,
    pub comment: Option<String>,
    pub error: bool,
    pub native: bool,
}

pub mod protocol;
mod spreadsheet;
mod trace;
pub use spreadsheet::{CellAlign, CellBorders, CellFormat, CellFormats};
pub use spreadsheet::{SheetLayout, ShiftDirection, SpreadsheetGrid, SpreadsheetView};
pub use trace::SpreadsheetTrace;

/// The result of importing a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    /// Lines of the script language, in construction order.
    pub script: Vec<String>,
    /// Original coordinates for free points on circles with a centre on a locus.
    pub locus_readers: Vec<geo_kernel::kernel::LocusReader>,
    pub cas_rows: Vec<SavedCasRow>,
    pub cas_visible: Option<bool>,
    /// The perspective of the file.
    pub layout: Option<layout::Layout>,
    pub toolbars: toolbar::Toolbars,
    /// The second graphics view.
    pub second_view: Option<export::View>,
    pub spreadsheet_view: Option<SpreadsheetView>,
    pub protocol: protocol::ProtocolSettings,
    /// Raster sources for replay without serializing or decoding them again.
    pub image_assets: Vec<geo_kernel::script::saved::Property>,
    /// The custom tools of the file.
    pub tools: geo_kernel::kernel::tools::Tools,
    /// Saved object presentation used when writing a construction.
    pub object_styles: std::collections::BTreeMap<String, export::ObjectStyle>,
    pub slider_animation: std::collections::BTreeMap<String, export::SliderAnimation>,
    /// Global JavaScript carried as inert archive data.
    pub javascript: Vec<u8>,
    /// Every object that could not be imported, including the objects that
    /// depend on one that was skipped.
    pub skipped: Vec<Skipped>,
    /// Labels of imported objects that the file hides (`<show object="false">`).
    pub hidden: Vec<String>,
    /// Object labels and the boolean labels that govern their visibility.
    pub conditions: Vec<(String, String)>,
    /// The kernel settings of the file.
    pub settings: Settings,
    /// The options of the file outside its construction.
    pub options: options::Options,
    /// The default styles of new objects, when the archive has them.
    pub defaults: Option<defaults::Defaults>,
    /// The primary graphics view, when the file supplies its size and transform.
    pub view: Option<export::View>,
    /// Offsets of object labels, in graphics-view pixels.
    pub label_offsets: std::collections::BTreeMap<String, (f64, f64)>,
    /// Things worth telling the user that are not an object (for example that
    /// the file was saved with continuity on).
    pub notes: Vec<String>,
    /// Polish notices for file data that could not be restored.
    pub load_warnings: Vec<String>,
    /// Objects whose kind or value disagrees with the file (relative
    /// tolerance `1e-9`). The object stays in the script.
    pub mismatched: Vec<Mismatch>,
}

impl Imported {
    fn warn(&mut self, diagnostic: String, message: String) {
        self.notes.push(diagnostic);
        self.load_warnings.push(message);
    }

    /// What the script needs before its first line: the tools and the images.
    pub fn assets(&self) -> Vec<geo_kernel::script::saved::Property> {
        let tools = self.tools.iter().cloned();
        tools
            .map(geo_kernel::script::saved::Property::Tool)
            .chain(self.image_assets.iter().cloned())
            .collect()
    }
}

/// An imported object whose computed value differs from the saved one.
#[derive(Clone, Debug, PartialEq)]
pub struct Mismatch {
    pub label: String,
    /// What the file saved (coordinates, matrix, value), as text.
    pub saved: String,
    /// What the kernel computed.
    pub computed: String,
}

/// An object that was not imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    /// The label of the object (empty when the object has none).
    pub label: String,
    /// The command name, or the element type for an object without a command.
    pub kind: String,
    pub reason: String,
}

/// The GUI and kernel settings of the file. None of them changes a value the
/// kernel computes; they are reported so that a consumer can use them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Base GUI font size used by older elements with additive sizes.
    pub gui_font_size: Option<i32>,
    /// Decimal places for display (`<decimals>`).
    pub decimals: Option<u32>,
    /// Significant figures for display (`<significantfigures>`).
    pub significant_figures: Option<u32>,
    /// `degree`, `radiant` or `degreesMinutesSeconds` (`<angleUnit>`).
    pub angle_unit: Option<String>,
    /// Whether the construction was saved with continuity on (`<continuous>`).
    pub continuous: bool,
    /// Whether the file was saved while its animation ran
    /// (`<startAnimation>`), which the reference starts again on load.
    pub start_animation: bool,
    /// `<scripting blocked>`: the update scripts do not run
    /// (`App.setBlockUpdateScripts`).
    pub scripting_blocked: bool,
    /// `<scripting disabled>`: no script runs (`App.setScriptingDisabled`).
    pub scripting_disabled: bool,
    /// The JavaScript library of the archive (`geogebra_javascript.js`),
    /// which is saved again; `None` for the one the reference starts with.
    pub library_javascript: Option<String>,
}

/// Why a file could not be read at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The zip archive is damaged or truncated.
    Zip(String),
    /// The archive has no `geogebra.xml`.
    MissingXml,
    /// The XML (or the text inside the archive) is damaged.
    Xml(String),
    /// A saved tag contains a number the reference reader refuses.
    UnreadableTag { label: String, tag: String },
    /// The file has no `<construction>`.
    NoConstruction,
    /// The unpacked XML is bigger than [`archive::MAX_XML_BYTES`].
    TooLarge,
    /// The archive lists more than [`archive::MAX_ZIP_ENTRIES`] entries.
    TooManyEntries(usize),
    /// The construction has more than [`xml::MAX_ITEMS`] items.
    TooManyItems,
    /// Tags nest deeper than [`xml::MAX_DEPTH`].
    TooDeep,
    /// A command lists more than [`xml::MAX_ARGUMENTS`] inputs or outputs.
    TooManyArguments(String),
    /// An attribute value is longer than [`xml::MAX_ATTRIBUTE_BYTES`].
    AttributeTooLong,
    /// A bug of the importer (the scratch construction disagrees with the
    /// lines it accepted).
    Internal(String),
    /// A number of an object that has to be read is not a number.
    BadNumber { label: String, text: String },
    /// Two objects have the same label.
    DuplicateLabel(String),
    /// The outputs of a command are numbered wrongly (`a0`, `a2`, ...).
    BadOutputs { command: String, detail: String },
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Zip(e) => write!(f, "not a readable zip archive: {e}"),
            ImportError::MissingXml => write!(f, "the archive has no geogebra.xml"),
            ImportError::Xml(e) => write!(f, "damaged XML: {e}"),
            ImportError::UnreadableTag { label, tag } => {
                write!(
                    f,
                    "damaged XML: `<{tag}>` of `{label}` has a number GeoGebra cannot read"
                )
            }
            ImportError::NoConstruction => write!(f, "the file has no construction"),
            ImportError::TooLarge => write!(
                f,
                "the construction is larger than {} MiB",
                archive::MAX_XML_BYTES >> 20
            ),
            ImportError::TooManyEntries(n) => write!(
                f,
                "the archive lists {n} entries, more than the {} allowed",
                archive::MAX_ZIP_ENTRIES
            ),
            ImportError::TooDeep => {
                write!(f, "the tags nest deeper than {} levels", xml::MAX_DEPTH)
            }
            ImportError::TooManyItems => {
                write!(f, "the construction has more than {} items", xml::MAX_ITEMS)
            }
            ImportError::TooManyArguments(c) => write!(
                f,
                "command `{}` lists more than {} inputs or outputs",
                convert::quote(c),
                xml::MAX_ARGUMENTS
            ),
            ImportError::AttributeTooLong => write!(
                f,
                "an attribute is longer than {} bytes",
                xml::MAX_ATTRIBUTE_BYTES
            ),
            ImportError::Internal(e) => write!(f, "internal error: {e}"),
            ImportError::BadNumber { label, text } => {
                write!(f, "object `{label}`: `{text}` is not a number")
            }
            ImportError::DuplicateLabel(l) => write!(f, "the label `{l}` is used twice"),
            ImportError::BadOutputs { command, detail } => {
                write!(f, "command `{command}`: {detail}")
            }
        }
    }
}

impl std::error::Error for ImportError {}

/// Imports a `.ggb` file or a bare `geogebra.xml`.
///
/// Limits: the unpacked XML at most [`archive::MAX_XML_BYTES`], an archive at
/// most [`archive::MAX_ZIP_ENTRIES`] entries, a construction at most
/// [`xml::MAX_ITEMS`] items. Beyond them the answer is an error, not an
/// attempt.
pub fn import(bytes: &[u8]) -> Result<Imported, ImportError> {
    let mut imported = import_for_replay(bytes)?;
    let assets = imported.assets();
    imported.image_assets.clear();
    let lines = assets.iter().map(|asset| asset.to_string());
    imported.script.splice(..0, lines);
    Ok(imported)
}

/// Import definitions and share decoded raster assets with the replay caller.
pub fn import_for_replay(bytes: &[u8]) -> Result<Imported, ImportError> {
    let mut doc = {
        let text = archive::extract_xml(bytes)?;
        xml::parse(&text)?
    };
    let (archive, archive_error) = if archive::is_zip(bytes) {
        let (archive, error) = archive::AssetArchive::index(bytes);
        (Some(archive), error)
    } else {
        (None, None)
    };
    if let Some(archive) = &archive {
        let bytes = archive.spreadsheet_metadata()?;
        if !bytes.is_empty() {
            let metadata =
                std::str::from_utf8(&bytes).map_err(|e| ImportError::Xml(e.to_string()))?;
            let wrapped = format!("<geogebra>{metadata}<construction/></geogebra>");
            let metadata = xml::parse_with_weight(&wrapped, doc.weight)?;
            doc.weight = metadata.weight;
            for (address, input) in metadata.spreadsheet_cells {
                if doc.spreadsheet_cells.insert(address, input).is_some() {
                    return Err(ImportError::DuplicateLabel(address.label()));
                }
                doc.archive_spreadsheet_cells.insert(address);
            }
        }
    }
    let mut library = tools::Library::default();
    // The sheet shows its cells, including the ones of the archive.
    if let Some(sheet) = &mut doc.spreadsheet_view {
        if let Some((row, column)) = doc
            .spreadsheet_cells
            .keys()
            .map(|address| (address.row, address.column))
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
        {
            sheet.grow_to(geo_kernel::spreadsheet::Address { column, row });
        }
    }
    if let Some(archive) = &archive {
        match archive.tools().and_then(|bytes| {
            let text = std::str::from_utf8(&bytes).map_err(xml::bad)?;
            tools::library(text, Some(archive), &Tools::default(), &mut doc.weight)
        }) {
            Ok(found) => library = found,
            Err(
                error @ (ImportError::TooLarge
                | ImportError::TooManyItems
                | ImportError::TooDeep
                | ImportError::TooManyArguments(_)
                | ImportError::AttributeTooLong),
            ) => return Err(error),
            Err(error) => library.notes.push(format!("custom tools: {error}")),
        }
    }
    let tools = Tools::new(library.tools);
    let mut imported = convert::convert_with_assets(doc, archive.as_ref(), tools)?;
    if !library.notes.is_empty() {
        imported.load_warnings.push(format!(
            "Nie udało się wczytać wszystkich narzędzi użytkownika (uwagi: {}).",
            library.notes.len()
        ));
        imported.notes.extend(library.notes);
    }
    if let Some(error) = archive_error {
        imported.warn(
            format!("Archive extras: {error}"),
            "Nie udało się wczytać dodatkowych danych z archiwum.".into(),
        );
    }
    if let Some(archive) = archive {
        match archive.javascript() {
            Ok(script) => {
                // the library the reference starts with needs no copy
                if !script.is_empty() && script != export::DEFAULT_LIBRARY_JAVASCRIPT.as_bytes() {
                    imported.settings.library_javascript =
                        Some(String::from_utf8_lossy(&script).into_owned());
                }
                imported.javascript = script;
            }
            Err(error) => imported.warn(
                format!("JavaScript library: {error}"),
                "Nie udało się wczytać biblioteki JavaScript.".into(),
            ),
        }
        match defaults::Defaults::from_archive(&archive) {
            Ok(styles) => imported.defaults = styles,
            Err(error) => imported.warn(
                format!("Default styles: {error}"),
                "Nie udało się wczytać domyślnych stylów obiektów.".into(),
            ),
        }
    }
    Ok(imported)
}

/// Whether `bytes` look like a construction file (a zip archive, or XML whose
/// root element is `geogebra`) and not like a script. Only the beginning is
/// looked at.
pub fn looks_like_construction(bytes: &[u8]) -> bool {
    if archive::is_zip(bytes) {
        return true;
    }
    let head = &bytes[..bytes.len().min(4096)];
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let mut rest = String::from_utf8_lossy(head);
    // Skip the declaration, comments and white space before the root.
    loop {
        let t = rest.trim_start();
        let after = if t.starts_with("<?") {
            t.find("?>").map(|i| &t[i + 2..])
        } else if t.starts_with("<!--") {
            t.find("-->").map(|i| &t[i + 3..])
        } else if t.starts_with("<!") {
            t.find('>').map(|i| &t[i + 1..])
        } else {
            return t.strip_prefix("<geogebra").is_some_and(|r| {
                r.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')
            });
        };
        match after {
            Some(a) => rest = std::borrow::Cow::Owned(a.to_string()),
            None => return false,
        }
    }
}
