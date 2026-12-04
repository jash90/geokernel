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
use geo_import::options::Options;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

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
    /// Tools or a table: the document stays.
    Into(PathBuf),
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

/// What a document is compared by, besides its undo history.
#[derive(Clone, Debug)]
struct Seen {
    step: u64,
    layout: u64,
    decor: [bool; 2],
    options: Options,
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
    /// The question whether to replace this file is open.
    pub overwrite: Option<PathBuf>,
    /// The lines of the dialog that asks for files.
    pub open_paths: Option<String>,
    /// The file chooser of the system; without it the dialog of paths asks.
    pub choose_files: Option<ChooseFiles>,
    /// The path in the dialog that asks for an image.
    pub image_path: Option<String>,
    /// The frames left to wait for an image of the system clipboard.
    pub clipboard_image: Option<u8>,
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

impl Files {
    /// What waits for the answer to the question about unsaved changes.
    pub fn question(&self) -> Option<&Next> {
        self.question.as_ref()
    }

    /// The folder of the last file (`getCurrentPath`).
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// A dialog of the File menu has the keyboard.
    pub fn asking(&self) -> bool {
        self.question.is_some()
            || self.overwrite.is_some()
            || self.open_paths.is_some()
            || self.image_path.is_some()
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

/// The path a document is saved to: a valid name that ends in `.ggb`.
pub fn save_path(path: &Path) -> PathBuf {
    let mut path = match path.file_name().and_then(OsStr::to_str) {
        Some(name) => path.with_file_name(file_name(name)),
        None => path.to_path_buf(),
    };
    if !has_extension(&path, "ggb") {
        path.as_mut_os_string().push(".ggb");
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

/// Whether the file opens into the document of the window instead of
/// replacing it.
fn opens_into(path: &Path) -> bool {
    has_extension(path, "ggt") || crate::spreadsheet::is_table_file(path)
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

impl App {
    fn seen(&self) -> Seen {
        Seen {
            step: self.wb.undo_position(),
            layout: self.wb.layout_changes(),
            decor: [self.decor.axes, self.decor.grid],
            options: self.wb.options().clone(),
        }
    }

    /// Looks for changes since the last frame. Nothing but a save or a new
    /// document makes them saved again (`setUnsaved`).
    pub fn track_changes(&mut self) {
        let same = self.files.seen.as_ref().map(|seen| {
            seen.step == self.wb.undo_position()
                && seen.layout == self.wb.layout_changes()
                && seen.decor == [self.decor.axes, self.decor.grid]
                && seen.options == *self.wb.options()
        });
        if same != Some(true) {
            self.files.changed |= same == Some(false);
            self.files.seen = Some(self.seen());
        }
    }

    /// `App.isSaved`: a document without objects has nothing to save.
    pub fn is_saved(&self) -> bool {
        !self.files.changed
            || (self.wb.object_ids().next().is_none() && self.wb.cas_rows().is_empty())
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

    /// The document was written to `path`.
    pub fn document_saved(&mut self, path: &Path) {
        self.files.changed = false;
        self.files.seen = Some(self.seen());
        self.files.written = Some(path.to_path_buf());
        self.source_path = Some(path.to_path_buf());
        self.remember_file(path);
        self.files.due = self.files.after_save.take();
    }

    /// Puts the file in front of the list of recent files.
    pub fn remember_file(&mut self, path: &Path) {
        if let Ok(path) = path.canonicalize() {
            self.files.folder = path.parent().map(Path::to_path_buf);
        }
        if self.files.recent.add(path) {
            self.save_recent();
        }
    }

    /// Writes the list where the preferences are kept, if there is a place.
    pub fn save_recent(&mut self) {
        if let Some(store) = &self.preferences {
            // The list is a convenience; a full disk must not be in the way.
            let _ = self.files.recent.save(store);
        }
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

    /// Where the document is saved without a question: the file this window
    /// wrote before. Another file may hold what a save here leaves out.
    pub fn save(&mut self) -> Saving {
        let written = self.files.written.clone().filter(|path| {
            self.source_path.as_ref() == Some(path)
                && std::fs::metadata(path)
                    .is_ok_and(|meta| meta.is_file() && !meta.permissions().readonly())
        });
        match written {
            Some(path) => Saving::To(path),
            None => {
                let path = match self.source_path.as_deref() {
                    Some(path) if has_extension(path, "ggb") => path.to_path_buf(),
                    Some(path) => save_path(&path.with_extension("")),
                    None => PathBuf::from("construction.ggb"),
                };
                self.save_path = Some(path.to_string_lossy().into_owned());
                Saving::Asks
            }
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
                .chain(["ggb", "ggt"].map(|extension| with_added_extension(file, extension)))
                .find(|file| file.is_file());
            let Some(file) = found else {
                openings.push(Opening::Missing(file.clone()));
                continue;
            };
            openings.push(if opens_into(&file) {
                Opening::Into(file)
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
    /// images go before documents. Images, tools and tables leave the
    /// document.
    pub fn open_dropped(&mut self, files: Vec<PathBuf>) {
        let (images, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| is_image(f));
        if !images.is_empty() {
            self.files.images = images;
            return;
        }
        let (into, documents): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| opens_into(f));
        if documents.is_empty() {
            self.files.due = Some(Next::Open(into));
        } else {
            let tools = into.into_iter().filter(|f| has_extension(f, "ggt"));
            self.ask_to_save(Next::Open(documents.into_iter().chain(tools).collect()));
        }
    }

    /// Places images in the active view (`GuiManagerD.loadImage`): between
    /// points at its lower quarters, as one undo step.
    pub fn insert_images(&mut self, images: Vec<Vec<u8>>) -> Result<(), String> {
        let [left, right, bottom, top] = self.view_borders().ok_or("no view")?;
        let (dx, y) = ((right - left) / 4.0, bottom + (top - bottom) / 4.0);
        self.select_tool(crate::tools::Tool::Move);
        let (id, error) = self
            .wb
            .insert_images(images, [(left + dx, y), (right - dx, y)]);
        if id.is_some() {
            self.select_only(id);
        }
        error.map_or(Ok(()), Err)
    }

    /// The file after the current one in its folder, the first after the
    /// last and in a window without a file.
    pub fn next_in_folder(&self) -> Option<PathBuf> {
        let folder = self.files.folder.as_ref()?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| has_extension(path, "ggb") && path.is_file())
            .collect();
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        let at = match &self.source_path {
            None => 0,
            Some(current) => {
                let name = current.file_name();
                let at = files.iter().position(|file| file.file_name() == name)?;
                (at + 1) % files.len()
            }
        };
        files.into_iter().nth(at)
    }

    /// The title of the window (`GeoGebraFrame.updateTitle`), with a mark
    /// while there are unsaved changes.
    pub fn title(&self) -> String {
        let name = self.source_path.as_deref().and_then(Path::file_name);
        let mut title = if self.is_saved() { "" } else { "*" }.to_owned();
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
