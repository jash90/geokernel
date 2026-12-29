// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/GuiManagerD.java (openFile, getDataFile, getImageFromFile, saveAs)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The file chooser of the system. The desktop program asks the system;
//! the tests and the window without a screen keep the dialogs of the window,
//! which take paths.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static SYSTEM: AtomicBool = AtomicBool::new(false);

/// The program asks the system for files from now on.
pub fn use_system_chooser() {
    SYSTEM.store(true, Ordering::Relaxed);
}

/// Whether the system has a file chooser to ask. macOS and Windows always
/// do. On Linux it is the desktop portal with a file chooser backend, or
/// zenity; without either the chooser would only fail, and the window keeps
/// its dialog of paths.
pub fn available() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::available()
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

/// What is chosen, and where the chooser starts.
pub(crate) enum Chooser<'a> {
    /// Documents, tools and web pages, several at once (`openFile`).
    Open(Option<&'a Path>, Option<&'a Path>),
    /// Native constructions for Insert File or Apply Template (`openFile`).
    Construction(Option<&'a Path>, &'static str),
    /// One picture (`getImageFromFile`).
    Image(Option<&'a Path>),
    /// A table for the spreadsheet (`getDataFile`).
    Data(Option<&'a Path>),
    /// The file to save to; the system asks before it replaces one.
    Save(&'a Path),
}

pub(crate) enum Chosen {
    Files(Vec<PathBuf>),
    Cancelled,
    /// The window asks with a dialog of its own.
    NotAsked,
}

pub(crate) fn choose(chooser: Chooser<'_>) -> Chosen {
    if !SYSTEM.load(Ordering::Relaxed) || !available() {
        return Chosen::NotAsked;
    }
    system(chooser)
}

/// The extensions of the pictures the Image tool reads.
pub(crate) const IMAGES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "bmp", "svg"];

/// The system chooser for `Files::choose_files`: documents, tools and web
/// pages, several at once, starting in `folder`.
pub fn choose_files(folder: Option<&Path>, current: Option<&Path>) -> Option<Vec<PathBuf>> {
    match choose(Chooser::Open(folder, current)) {
        Chosen::Files(files) => Some(files),
        Chosen::Cancelled | Chosen::NotAsked => None,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn system(chooser: Chooser<'_>) -> Chosen {
    let dialog = rfd::FileDialog::new();
    let start = |dialog: rfd::FileDialog, folder: Option<&Path>| match folder {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    };
    let files = match chooser {
        Chooser::Open(folder, current) => {
            let dialog = start(
                dialog,
                current
                    .and_then(Path::parent)
                    .filter(|p| !p.as_os_str().is_empty())
                    .or(folder),
            );
            let dialog = match current.and_then(Path::file_name) {
                Some(name) => dialog.set_file_name(name.to_string_lossy()),
                None => dialog,
            };
            let dialog = dialog
                .set_title("Otwórz")
                .add_filter("Pliki GeoGebry", &["ggb", "ggt", "html", "htm"])
                .add_filter("Skrypty", &["geo", "txt"])
                .add_filter("Tabele", &["csv", "dat"]);
            // The macOS chooser takes the union of the extensions. Other
            // systems offer a separate filter for files without an extension.
            if cfg!(target_os = "macos") {
                dialog.pick_files()
            } else {
                dialog.add_filter("Wszystkie pliki", &["*"]).pick_files()
            }
        }
        Chooser::Construction(folder, title) => start(dialog, folder)
            .set_title(title)
            .add_filter("Konstrukcja GeoGebry", &["ggb"])
            .pick_files(),
        Chooser::Image(folder) => start(dialog, folder)
            .add_filter("Obraz", &IMAGES)
            .pick_file()
            .map(|file| vec![file]),
        Chooser::Data(folder) => start(dialog, folder)
            .set_title("Otwórz")
            .add_filter("Dane", &["txt", "csv", "dat"])
            .pick_file()
            .map(|file| vec![file]),
        Chooser::Save(path) => {
            let dialog = start(dialog, path.parent().filter(|p| !p.as_os_str().is_empty()));
            let dialog = match path.file_name() {
                Some(name) => dialog.set_file_name(name.to_string_lossy()),
                None => dialog,
            };
            // The first filter names the extension the system adds.
            let mut filters = [("Pliki GeoGebry", ["ggb"]), ("Skrypty", ["geo"])];
            if geo_app_core::files::is_script(path) {
                filters.reverse();
            }
            let [(first, extension), (second, other)] = filters;
            dialog
                .add_filter(first, &extension)
                .add_filter(second, &other)
                .save_file()
                .map(|file| vec![file])
        }
    };
    match files {
        Some(files) if !files.is_empty() => Chosen::Files(files),
        _ => Chosen::Cancelled,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn system(_: Chooser<'_>) -> Chosen {
    Chosen::NotAsked
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};

    /// The interface a portal backend declares for file choosers.
    const FILE_CHOOSER: &str = "org.freedesktop.impl.portal.FileChooser";

    pub fn available() -> bool {
        let env = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let data_dirs = data_dirs(env("XDG_DATA_HOME"), env("HOME"), env("XDG_DATA_DIRS"));
        let session_bus = env("DBUS_SESSION_BUS_ADDRESS").is_some()
            || env("XDG_RUNTIME_DIR").is_some_and(|dir| Path::new(&dir).join("bus").exists());
        // Inside a Flatpak sandbox the portal is always there.
        Path::new("/.flatpak-info").exists()
            || (session_bus && portal(&data_dirs))
            || on_path("zenity", env("PATH"))
    }

    /// The data folders of the XDG base directories, the user's first.
    pub(super) fn data_dirs(
        data_home: Option<std::ffi::OsString>,
        home: Option<std::ffi::OsString>,
        data_dirs: Option<std::ffi::OsString>,
    ) -> Vec<PathBuf> {
        let home = data_home
            .map(PathBuf::from)
            .or_else(|| home.map(|home| Path::new(&home).join(".local/share")));
        let system = data_dirs.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        home.into_iter()
            .chain(std::env::split_paths(&system))
            .collect()
    }

    /// The portal can be started on the session bus and a backend of it
    /// chooses files.
    pub(super) fn portal(data_dirs: &[PathBuf]) -> bool {
        let service = data_dirs.iter().any(|dir| {
            dir.join("dbus-1/services/org.freedesktop.portal.Desktop.service")
                .is_file()
        });
        let backend = data_dirs.iter().any(|dir| {
            let Ok(entries) = std::fs::read_dir(dir.join("xdg-desktop-portal/portals")) else {
                return false;
            };
            entries.filter_map(Result::ok).any(|entry| {
                let path = entry.path();
                path.extension().is_some_and(|e| e == "portal")
                    && std::fs::read_to_string(&path).is_ok_and(|text| text.contains(FILE_CHOOSER))
            })
        });
        service && backend
    }

    fn on_path(program: &str, path: Option<std::ffi::OsString>) -> bool {
        path.is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        struct Dir(PathBuf);

        impl Dir {
            fn new(name: &str) -> Dir {
                let dir = std::env::temp_dir()
                    .join(format!("geokernel-chooser-{name}-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).unwrap();
                Dir(dir)
            }

            fn file(&self, path: &str, text: &str) {
                let path = self.0.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn the_portal_needs_its_service_and_a_file_chooser_backend() {
            let dir = Dir::new("portal");
            let dirs = [dir.0.clone()];
            assert!(!portal(&dirs), "nothing installed");
            dir.file(
                "dbus-1/services/org.freedesktop.portal.Desktop.service",
                "[D-BUS Service]\n",
            );
            assert!(!portal(&dirs), "the portal without a backend");
            dir.file(
                "xdg-desktop-portal/portals/wlr.portal",
                "[portal]\nInterfaces=org.freedesktop.impl.portal.Screenshot\n",
            );
            assert!(!portal(&dirs), "a backend without a file chooser");
            dir.file(
                "xdg-desktop-portal/portals/gtk.portal",
                "[portal]\nInterfaces=org.freedesktop.impl.portal.FileChooser;\n",
            );
            assert!(portal(&dirs));
        }

        #[test]
        fn data_dirs_follow_the_base_directories() {
            assert_eq!(
                data_dirs(None, Some("/home/u".into()), None),
                [
                    PathBuf::from("/home/u/.local/share"),
                    "/usr/local/share".into(),
                    "/usr/share".into()
                ]
            );
            assert_eq!(
                data_dirs(
                    Some("/d".into()),
                    Some("/home/u".into()),
                    Some("/a:/b".into())
                ),
                [PathBuf::from("/d"), "/a".into(), "/b".into()]
            );
        }

        #[test]
        fn zenity_is_found_on_the_path() {
            let dir = Dir::new("zenity");
            let path = std::env::join_paths([dir.0.join("bin"), dir.0.clone()]).unwrap();
            assert!(!on_path("zenity", Some(path.clone())));
            dir.file("zenity", "");
            assert!(on_path("zenity", Some(path)));
            assert!(!on_path("zenity", None));
        }
    }
}
