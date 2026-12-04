//! The file chooser of the system for File, Open (`GuiManagerD.openFile`).
//
// Reference (GeoGebra rev 112919f2d450ec7430a5cd3b65dba226fdc43b74):
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/GuiManagerD.java (openFile)

use std::path::{Path, PathBuf};

/// Asks for one or more files (`setMultiSelectionEnabled(true)`), starting
/// in `folder` (`getCurrentPath`) with the file of the document selected.
/// Nothing when the user cancels.
pub fn choose_files(folder: Option<&Path>, current: Option<&Path>) -> Option<Vec<PathBuf>> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Otwórz")
        // GeoGebra files, and the scripts and tables the window also reads.
        .add_filter("Pliki GeoGebra", &["ggb", "ggt", "geo"])
        .add_filter("Tabele", &["csv", "txt", "dat"]);
    // The macOS panel takes the union of the filters; elsewhere this is the
    // choice of the file chooser that accepts everything.
    if !cfg!(target_os = "macos") {
        dialog = dialog.add_filter("Wszystkie pliki", &["*"]);
    }
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    if let Some(name) = current.and_then(Path::file_name) {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    dialog.pick_files()
}
