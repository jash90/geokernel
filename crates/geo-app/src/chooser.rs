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
    // A cancelled zenity dialog answers with no files.
    dialog.pick_files().filter(|files| !files.is_empty())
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
