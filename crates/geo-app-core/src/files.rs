// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/GuiManagerD.java (doOpenFiles, save, saveAs)
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java (saveCurrentFile, exit, fileNew)
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/GlobalKeyDispatcherD.java (handleCtrlShiftN)
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/app/GeoGebraFrame.java (updateTitle)
//   source/shared/common/src/main/java/org/geogebra/common/main/App.java (isSaved)
//   source/shared/common/src/main/java/org/geogebra/common/util/Util.java (processFilename)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The File menu: whether the document has unsaved changes, the question
//! about them and what waits for its answer, and which files open where.
//! The window reads and writes the files and runs the other windows.

use crate::app::App;
use crate::recent::Recent;
use geo_import::options::{Options, Section};
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub mod html;

/// What a window does once its changes are saved or given up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// An empty document in this window (`fileNew`).
    New,
    /// The dialog that asks for files (`openFile`).
    AskForFiles,
    Open(Vec<PathBuf>),
    /// The next file of the folder (`handleCtrlShiftN`).
    NextInFolder,
    Close,
}

/// The answers to the question about unsaved changes (`saveCurrentFile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Save,
    DontSave,
    Cancel,
}

/// What the other windows have to do with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    NewWindow,
    OpenInNewWindow(PathBuf),
    /// Brings the window with the file to the front.
    Show(PathBuf),
    Close,
    CloseAll,
}

/// One of the files that were asked for, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opening {
    Here(PathBuf),
    /// Tools: the document stays.
    Into(PathBuf),
    /// A web page replaces the document without inheriting its save path.
    Page(PathBuf),
    Elsewhere(PathBuf),
    Show(PathBuf),
    Missing(PathBuf),
}

/// What a save decided (`GuiManagerD.save`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saving {
    To(PathBuf),
    /// The Save As dialog is open.
    Asks,
}

/// What a document is compared by, besides its undo history. The panels
/// are not: moving or showing them marks nothing in the reference.
#[derive(Clone, Debug)]
struct Seen {
    step: u64,
    marks: u64,
    decor: [bool; 2],
    options: Options,
    toolbars: geo_import::toolbar::Toolbars,
    /// The properties or the options are open.
    dialog: bool,
}

/// Asks for files to open (`openFile`): it starts in the folder and selects
/// the file of the document; nothing when the user cancels.
pub type ChooseFiles = fn(folder: Option<&Path>, current: Option<&Path>) -> Option<Vec<PathBuf>>;

#[derive(Debug, Default)]
pub struct Files {
    changed: bool,
    /// The document as it was last looked at; nothing after it was loaded.
    seen: Option<Seen>,
    /// The question about unsaved changes is open.
    question: Option<Next>,
    /// Waits for the Save As dialog.
    after_save: Option<Next>,
    /// What the window does in this frame.
    pub due: Option<Next>,
    /// The Save As dialog was opened for a script.
    pub as_script: bool,
    /// The question whether to replace this file is open.
    pub overwrite: Option<PathBuf>,
    /// The lines of the Insert File or Apply Template chooser.
    pub construction_path: Option<(ConstructionAction, String)>,
    /// The files chosen there that wait for their turn.
    pub constructions: VecDeque<(ConstructionAction, PathBuf)>,
    /// Insert File is waiting for a duplicate-label decision on this file.
    pub insert_clipboard: Option<(
        crate::workbench::clipboard::Clipboard,
        Option<String>,
        PathBuf,
    )>,
    /// What the window tells after a file was inserted.
    pub insert_result: Option<String>,
    /// The lines of the dialog that asks for files.
    pub open_paths: Option<String>,
    /// The file chooser of the system; without it the dialog of paths asks.
    pub choose_files: Option<ChooseFiles>,
    /// The path in the dialog that asks for an image.
    pub image_path: Option<String>,
    /// The path in the dialog that asks for a table (`getDataFile`).
    pub data_path: Option<String>,
    /// Images that were dropped.
    pub images: Vec<PathBuf>,
    pub recent: Recent,
    pub requests: Vec<Request>,
    /// The files of all the windows, this one included.
    pub open_files: Vec<PathBuf>,
    /// How many windows there are besides this one.
    pub other_windows: usize,
    /// The place of this window among all of them, from 1.
    pub number: usize,
    /// The file this window wrote last: nothing is lost by writing it again.
    written: Option<PathBuf>,
    /// The folder of the last file (`currentPath`).
    folder: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug)]
pub enum ConstructionAction {
    Insert,
    Template,
}

impl Files {
    /// What waits for the answer to the question about unsaved changes.
    pub fn question(&self) -> Option<&Next> {
        self.question.as_ref()
    }

    /// The folder of the last file (`getCurrentPath`, `currentPath`), where choosers start.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Whether this window wrote its document to `path` last.
    pub fn wrote(&self, path: &Path) -> bool {
        self.written.as_deref() == Some(path)
    }

    /// A dialog of the File menu has the keyboard.
    pub fn asking(&self) -> bool {
        self.question.is_some()
            || self.overwrite.is_some()
            || self.open_paths.is_some()
            || self.construction_path.is_some()
            || self.insert_clipboard.is_some()
            || self.insert_result.is_some()
            || self.image_path.is_some()
            || self.data_path.is_some()
    }
}

pub fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// The name of a file without the characters a name cannot have
/// (`Util.processFilename`).
pub fn file_name(name: &str) -> String {
    let name = name.replace(['<', '>', '"', ':', '*', '/', '\\', '?', '£', '|'], "_");
    name.trim().to_owned()
}

/// The extension of a script, the text format of this application.
const SCRIPT: &str = "geo";

/// Whether a document saved to `path` is written as a script.
pub fn is_script(path: &Path) -> bool {
    has_extension(path, SCRIPT)
}

/// Whether the text is a script this application saved.
pub fn is_saved_script(text: &[u8]) -> bool {
    text.starts_with(crate::scriptlog::SNAPSHOT_HEADER.as_bytes())
}

/// Whether the file at `path` is a script this application saved. One
/// written or annotated by hand has what a save would not keep.
fn holds_saved_script(path: &Path) -> bool {
    is_script(path)
        && std::fs::read_to_string(path)
            .is_ok_and(|text| crate::scriptlog::is_untouched_script(&text))
}

/// The path a document is saved to: a valid name that ends in `.ggb`, or in
/// `.geo` for a script. Any other name gets `.ggb`.
pub fn save_path(path: &Path) -> PathBuf {
    save_path_with(path, "ggb")
}

/// The same for the dialog that saves a script: any other name gets `.geo`.
pub fn script_path(path: &Path) -> PathBuf {
    save_path_with(path, SCRIPT)
}

fn save_path_with(path: &Path, extension: &str) -> PathBuf {
    let mut path = match path.file_name().and_then(OsStr::to_str) {
        Some(name) => path.with_file_name(file_name(name)),
        None => path.to_path_buf(),
    };
    if !has_extension(&path, "ggb") && !is_script(&path) {
        path.as_mut_os_string().push(".");
        path.as_mut_os_string().push(extension);
    }
    path
}

/// `path.extension` for a path that does not end in `.ggb`.
fn with_added_extension(path: &Path, extension: &str) -> PathBuf {
    let mut path = if has_extension(path, "ggb") {
        path.with_extension("")
    } else {
        path.to_path_buf()
    };
    path.as_mut_os_string().push(".");
    path.as_mut_os_string().push(extension);
    path
}

/// The extensions tried in turn for a file that is not there
/// (`doOpenFiles`); `.off` is a polyhedron of the 3D view.
const EXTENSIONS: [&str; 4] = ["ggb", "ggt", "html", "htm"];

/// Whether the bytes are a construction file, by their content.
pub fn is_construction(bytes: &[u8]) -> bool {
    geo_import::looks_like_construction(bytes)
}

/// Reads a native document for insertion or use as a style template. A name
/// that is not there is tried with its extension (`GuiManagerD.openFile`).
pub fn read_construction(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let limit = geo_import::archive::MAX_XML_BYTES;
    let added = with_added_extension(path, "ggb");
    let path = if path.exists() { path } else { &added };
    std::fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit || !is_construction(&bytes) {
        return Err("Nie można odczytać konstrukcji GeoGebry.".into());
    }
    Ok(bytes)
}

/// A web page that may hold a construction (`FileExtensions.HTML`, `HTM`).
pub fn is_web_page(path: &Path) -> bool {
    has_extension(path, "html") || has_extension(path, "htm")
}

/// What a drop on the window takes besides images (`FileDropTargetListener`):
/// documents and tools; `.geo` scripts and `.xml` constructions are files of
/// this application.
fn is_dropped_document(path: &Path) -> bool {
    ["ggb", "ggt", "geo", "xml"]
        .iter()
        .any(|e| has_extension(path, e))
}

/// Whether the name is one of an image (`ImageIO`, SVG).
fn is_image(path: &Path) -> bool {
    ["png", "jpg", "jpeg", "gif", "bmp", "svg"]
        .iter()
        .any(|extension| has_extension(path, extension))
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// The settings whose dialog rows call no `setUnsaved` (`OptionsAdvancedD`):
/// they mark the document only when the options are closed.
const UNMARKED: [(Section, &str, &str); 4] = [
    (Section::Kernel, "coordStyle", "val"),
    (Section::Kernel, "localization", "labels"),
    (Section::Gui, "tooltipSettings", "language"),
    (Section::Gui, "tooltipSettings", "timeout"),
];

/// Whether the options differ in a setting that marks the document.
fn options_marked(a: &Options, b: &Options) -> bool {
    if a == b {
        return false;
    }
    let strip = |options: &Options| {
        let mut options = options.clone();
        for (section, tag, key) in UNMARKED {
            options.set(section, tag, None, key, None);
        }
        options
    };
    strip(a) != strip(b)
}

impl App {
    fn seen(&self) -> Seen {
        Seen {
            step: self.wb.stored_steps(),
            marks: self.wb.unsaved_marks(),
            decor: [self.decor.axes, self.decor.grid],
            options: self.wb.options().clone(),
            toolbars: self.wb.toolbars().clone(),
            dialog: self.properties.is_some() || self.options.is_some(),
        }
    }

    /// Looks for changes since the last frame. Nothing but a save or a new
    /// document makes them saved again. What marks them (`setUnsaved`): a
    /// stored undo step (`notifyUnsaved`), a change of the options, of the
    /// toolbar or of the construction step, a recomputation, and closing
    /// the properties (`PropertiesViewD.closeDialog` stores undo info
    /// whether anything changed or not).
    pub fn track_changes(&mut self) {
        let dialog = self.properties.is_some() || self.options.is_some();
        let Some(seen) = &self.files.seen else {
            self.files.seen = Some(self.seen());
            return;
        };
        // the release decides whether a drag or a new point stores a step
        if self.wb.gesture_open() || self.tool_press.is_some() {
            return;
        }
        let changed = seen.step != self.wb.stored_steps()
            || seen.marks != self.wb.unsaved_marks()
            || seen.decor != [self.decor.axes, self.decor.grid]
            || options_marked(&seen.options, self.wb.options())
            || seen.toolbars != *self.wb.toolbars();
        if changed || seen.dialog != dialog || seen.options != *self.wb.options() {
            self.files.changed |= changed || (seen.dialog && !dialog);
            self.files.seen = Some(self.seen());
        }
    }

    /// `App.isSaved`: a construction that has not started, without objects
    /// and custom tools, has nothing to save (`Construction.isStarted`).
    pub fn is_saved(&self) -> bool {
        !self.files.changed
            || (self.wb.object_ids().next().is_none()
                && self.wb.cas_rows().is_empty()
                && self.wb.custom_tools().is_empty()
                && self.wb.file_import_losses() == (0, 0))
    }

    /// The document of the window was just loaded from `path`, or is new.
    pub fn document_loaded(&mut self, path: Option<&Path>) {
        self.files.changed = false;
        self.kept_rectangle = None;
        // The first frame may still arrange the panels.
        self.files.seen = None;
        self.files.written = None;
        self.source_path = path.map(Path::to_path_buf);
        if let Some(path) = path {
            self.remember_file(path);
        }
    }

    /// An embedded construction has no writable document of its own.
    pub fn web_page_loaded(&mut self) {
        self.document_loaded(None);
    }

    /// A file failed to load (`AppD.loadXML` sets no current file): the
    /// document stays, without a file.
    pub fn document_not_loaded(&mut self) {
        self.source_path = None;
        self.files.written = None;
    }

    /// The document was written to `path`.
    pub fn document_saved(&mut self, path: &Path) {
        self.wb.saved_native_copy();
        self.files.changed = false;
        self.files.seen = Some(self.seen());
        self.files.written = Some(path.to_path_buf());
        self.source_path = Some(path.to_path_buf());
        self.remember_file(path);
        self.files.due = self.files.after_save.take();
    }

    /// Puts the file in front of the list of recent files. The list is
    /// written when a window closes (`GeoGebraFrame.setVisible`).
    pub fn remember_file(&mut self, path: &Path) {
        if let Ok(path) = path.canonicalize() {
            self.files.folder = path.parent().map(Path::to_path_buf);
        }
        self.files.recent.add(path);
    }

    /// Does `next`, or asks about unsaved changes first.
    pub fn ask_to_save(&mut self, next: Next) {
        self.wb.finish_style_edits();
        self.track_changes();
        if self.is_saved() {
            self.files.due = Some(next);
        } else {
            self.files.question = Some(next);
        }
    }

    /// The answer to the question about unsaved changes.
    pub fn answer(&mut self, answer: Answer) -> Option<Saving> {
        let next = self.files.question.take()?;
        match answer {
            Answer::Cancel => None,
            Answer::DontSave => {
                self.files.due = Some(next);
                None
            }
            Answer::Save => {
                self.files.after_save = Some(next);
                Some(self.save())
            }
        }
    }

    /// Saves to the current writable native file or the file this window wrote.
    pub fn save(&mut self) -> Saving {
        let current = self.source_path.clone().filter(|path| {
            (self.files.written.as_ref() == Some(path)
                || has_extension(path, "ggb")
                || holds_saved_script(path))
                && self.wb.can_save_native()
                && std::fs::metadata(path)
                    .is_ok_and(|meta| meta.is_file() && !meta.permissions().readonly())
        });
        match current {
            Some(path) => Saving::To(path),
            None => {
                let path = match self.source_path.as_deref() {
                    Some(path) if !self.wb.can_save_native() => {
                        let mut name = path.file_stem().unwrap_or_default().to_os_string();
                        name.push("-kopia.ggb");
                        path.with_file_name(name)
                    }
                    Some(path) if has_extension(path, "ggb") => path.to_path_buf(),
                    Some(path) => save_path(&path.with_extension("")),
                    None => PathBuf::from("construction.ggb"),
                };
                self.files.as_script = false;
                self.save_path = Some(path.to_string_lossy().into_owned());
                Saving::Asks
            }
        }
    }

    /// The file the path of the Save As dialog stands for.
    pub fn destination(&self, path: &Path) -> PathBuf {
        if self.files.as_script {
            script_path(path)
        } else {
            save_path(path)
        }
    }

    /// Ends the Save As dialog without a file: what waited for it is off.
    pub fn cancel_save(&mut self) {
        self.save_path = None;
        self.files.overwrite = None;
        self.files.after_save = None;
    }

    /// Takes back what waits for an answer.
    pub fn cancel_questions(&mut self) {
        self.cancel_save();
        self.files.question = None;
        self.files.open_paths = None;
        self.files.construction_path = None;
        self.files.constructions.clear();
        self.files.insert_clipboard = None;
        self.files.insert_result = None;
        self.files.data_path = None;
        self.files.image_path = None;
    }

    /// What becomes of the files that were asked for (`doOpenFiles`): the
    /// first document opens in this window, the others in new ones, and a
    /// window that has the file already comes to the front.
    pub fn openings(&self, files: &[PathBuf]) -> Vec<Opening> {
        let mut documents = 0;
        let mut openings = Vec::new();
        for file in files {
            let found = std::iter::once(file.clone())
                .chain(EXTENSIONS.map(|extension| with_added_extension(file, extension)))
                .find(|file| file.is_file());
            let Some(file) = found else {
                openings.push(Opening::Missing(file.clone()));
                continue;
            };
            openings.push(if has_extension(&file, "ggt") {
                Opening::Into(file)
            } else if is_web_page(&file) {
                Opening::Page(file)
            } else if self.files.open_files.iter().any(|f| same_file(f, &file)) {
                if documents > 0 {
                    continue;
                }
                Opening::Show(file)
            } else {
                documents += 1;
                match documents {
                    1 => Opening::Here(file),
                    _ => Opening::Elsewhere(file),
                }
            });
        }
        openings
    }

    /// A row of the list of recent files: a file that is gone does nothing,
    /// and one that is open already needs no question.
    pub fn open_recent(&mut self, file: &Path) {
        if !file.exists() {
            return;
        }
        if self.files.open_files.iter().any(|f| same_file(f, file)) {
            self.files.requests.push(Request::Show(file.to_path_buf()));
        } else {
            self.ask_to_save(Next::Open(vec![file.to_path_buf()]));
        }
    }

    /// Files dropped on the window (`EuclidianViewD`, `FileDropTargetListener`):
    /// images go before documents, and other files are passed over. Tools
    /// alone leave the document without a question.
    pub fn open_dropped(&mut self, files: Vec<PathBuf>) {
        let (images, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| is_image(f));
        if !images.is_empty() {
            self.files.images = images;
            return;
        }
        let files: Vec<_> = files
            .into_iter()
            .filter(|f| is_dropped_document(f))
            .collect();
        if files.is_empty() {
            return;
        }
        if files.iter().all(|f| has_extension(f, "ggt")) {
            self.files.due = Some(Next::Open(files));
        } else {
            self.ask_to_save(Next::Open(files));
        }
    }

    /// Places images in the active view (`GuiManagerD.loadImage`): between
    /// points at its lower quarters, as one undo step.
    pub fn insert_images(&mut self, images: Vec<Vec<u8>>) -> Result<(), String> {
        let [left, right, bottom, top] = self.view_borders().ok_or("no view")?;
        let (dx, y) = ((right - left) / 4.0, bottom + (top - bottom) / 4.0);
        self.select_tool(crate::tools::Tool::Move);
        // `GuiManagerD.loadImage` stores no checkpoint
        let (id, error) = self
            .wb
            .without_checkpoint(|w| w.insert_images(images, [(left + dx, y), (right - dx, y)]));
        if id.is_some() {
            self.select_only(id);
        }
        error.map_or(Ok(()), Err)
    }

    /// The file after the current one in its folder, the first after the
    /// last and in a window without a file.
    pub fn next_in_folder(&self) -> Option<PathBuf> {
        let last_file_folder = || {
            let file = self.files.recent.files().first()?;
            file.exists().then(|| file.parent()).flatten()
        };
        let default_folder = || {
            if cfg!(target_os = "macos") {
                return Some(PathBuf::from(std::env::var_os("HOME")?).join("Documents"));
            }
            None
        };
        let folder = self
            .files
            .folder()
            .or_else(last_file_folder)
            .map(Path::to_path_buf)
            .or_else(default_folder)?;
        let entries: Vec<_> = std::fs::read_dir(folder)
            .ok()?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir() || has_extension(path, "ggb"))
            .collect();
        let Some(current) = &self.source_path else {
            return entries.into_iter().next();
        };
        let mut files: Vec<_> = entries.iter().filter(|path| path.is_file()).collect();
        files.sort_by(|a, b| {
            let a = a.file_name().unwrap_or_default().to_string_lossy();
            let b = b.file_name().unwrap_or_default().to_string_lossy();
            a.encode_utf16().cmp(b.encode_utf16())
        });
        let at = files
            .iter()
            .position(|file| file.file_name() == current.file_name())?;
        files
            .into_iter()
            .nth(at + 1)
            .or_else(|| entries.first())
            .cloned()
    }

    /// The title of the window (`GuiManagerD.updateFrameTitle`): no mark
    /// for unsaved changes.
    pub fn title(&self) -> String {
        let name = self.source_path.as_deref().and_then(Path::file_name);
        let mut title = String::new();
        match name {
            Some(name) => title.push_str(&name.to_string_lossy()),
            None if self.files.other_windows > 0 => {
                title.push_str(&format!("geokernel ({})", self.files.number));
            }
            None => title.push_str("geokernel"),
        }
        title
    }
}

#[cfg(test)]
mod tests;
