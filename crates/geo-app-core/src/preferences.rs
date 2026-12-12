// What is kept follows GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/GeoGebraPreferencesD.java
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLio.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The preferences of the program: the options and the default styles a new
//! document starts with, and the options no document keeps. They live in
//! two files of the program, never in a document.

use geo_import::defaults::Defaults;
use geo_import::options::{Options, Section, Window};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preferences {
    /// The options of the program.
    pub program: Options,
    /// The options of a new document.
    pub document: Options,
    /// The default styles of a new document.
    pub defaults: Defaults,
    /// The window of a new document.
    pub window: Window,
    /// The custom tools of a new document: a `.ggt` file, empty for none.
    pub tools: Vec<u8>,
}

/// Keeps the size of the window (`handleWindowSize`).
pub fn set_window_size(preferences: &mut Preferences, width: u32, height: u32) {
    for (key, value) in [("width", width), ("height", height)] {
        let value = Some(value.max(1).to_string());
        preferences
            .program
            .set(Section::Gui, "window", None, key, value);
    }
}

/// The size a new window of the program has, as it was kept.
pub fn window_size(preferences: &Preferences) -> Option<[f32; 2]> {
    size_in(&preferences.program)
}

pub(crate) fn size_in(options: &Options) -> Option<[f32; 2]> {
    let size = |key| {
        let value = options.get(Section::Gui, "window", None, key)?;
        value.parse::<u16>().ok().filter(|&v| v > 0).map(f32::from)
    };
    Some([size("width")?, size("height")?])
}

/// A bigger file is not read.
pub const MAX_BYTES: u64 = 1 << 20;

/// The names of the reference's files, which have the same content.
const OPTIONS_FILE: &str = "prefs.xml";
const DEFAULTS_FILE: &str = "defaults.xml";
const TOOLS_FILE: &str = "macros.ggt";

/// A bigger file of tools is not read: it holds their icons.
pub const MAX_TOOLS_BYTES: u64 = 64 << 20;

/// The directory with the preferences.
#[derive(Clone, Debug)]
pub struct Store(PathBuf);

impl Store {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self(directory.into())
    }

    /// The place of every user (`GeoGebraPreferencesD.PREFS_PATH`): the
    /// application data on Windows, a hidden folder of the home directory
    /// elsewhere. `None` when the system names neither.
    pub fn of_user() -> Option<Self> {
        let windows = cfg!(windows);
        let name = if windows { "APPDATA" } else { "HOME" };
        Self::of_user_in(std::env::var_os(name).map(PathBuf::from), windows)
    }

    fn of_user_in(base: Option<PathBuf>, windows: bool) -> Option<Self> {
        let base = base.filter(|base| !base.as_os_str().is_empty())?;
        let folder = if windows { "geokernel" } else { ".geokernel" };
        Some(Self(base.join(folder).join("prefs")))
    }

    pub fn directory(&self) -> &Path {
        &self.0
    }

    /// The saved preferences. What is missing or damaged is the program's.
    pub fn load(&self) -> Preferences {
        let read = |name: &str| read(&self.0.join(name));
        let (program, document, window) = read(OPTIONS_FILE)
            .and_then(|xml| geo_import::options::read_preferences(&xml).ok())
            .unwrap_or_default();
        Preferences {
            program,
            document,
            window,
            defaults: read(DEFAULTS_FILE)
                .and_then(|xml| Defaults::from_file(&xml).ok())
                .unwrap_or_default(),
            tools: read_bytes(&self.0.join(TOOLS_FILE), MAX_TOOLS_BYTES).unwrap_or_default(),
        }
    }

    pub fn save(&self, preferences: &Preferences) -> io::Result<()> {
        std::fs::create_dir_all(&self.0)?;
        let invalid =
            |e: geo_import::export::ExportError| io::Error::new(io::ErrorKind::InvalidData, e);
        let options = geo_import::options::preferences_xml(
            &preferences.program,
            &preferences.document,
            &preferences.window,
        )
        .map_err(invalid)?;
        let defaults = preferences.defaults.file().map_err(invalid)?;
        write(&self.0.join(OPTIONS_FILE), options.as_bytes())?;
        write(&self.0.join(DEFAULTS_FILE), defaults.as_bytes())?;
        // `GeoGebraPreferencesD.saveXMLPreferences` keeps the tools too.
        let tools = self.0.join(TOOLS_FILE);
        if preferences.tools.is_empty() {
            match std::fs::remove_file(&tools) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            write(&tools, &preferences.tools)
        }
    }
}

/// The text of a file that is not too big.
pub(crate) fn read(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// The bytes of a file of at most `limit` bytes.
fn read_bytes(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    std::fs::read(path).ok()
}

/// Replaces a file in one step, so that a crash leaves the old one.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let partial = path.with_extension("partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Opt;
    use crate::workbench::Workbench;

    fn directory(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("geokernel-{name}-{}", std::process::id()));
        // a persistent temporary directory may hold one of an earlier run
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_new_document_starts_with_the_saved_options() {
        let store = Store::new(directory("preferences"));
        assert_eq!(store.load(), Preferences::default());
        let mut wb = Workbench::default();
        for (option, value) in [
            (Opt::GridType, "1"),
            (Opt::XLabel, "<a & \"b\">"),
            (Opt::Rounding, "10"),
            (Opt::Tooltips, "2"),
            (Opt::AlgebraSort, "0"),
            (Opt::Labeling, "3"),
        ] {
            wb.set_option(option, value).unwrap();
        }
        wb.set_default(
            crate::defaults::LINE,
            crate::properties::Field::Thickness,
            "8",
        )
        .unwrap();
        store.save(&wb.preferences()).unwrap();
        let saved = store.load();
        assert_eq!(saved, wb.preferences());

        let mut wb = Workbench::default();
        wb.set_preferences(saved);
        wb.load_script("A = (1, 1)\n").unwrap();
        assert_eq!(wb.option_value(Opt::GridType), "1");
        assert_eq!(wb.option_value(Opt::XLabel), "<a & \"b\">");
        assert_eq!(wb.option_value(Opt::Tooltips), "2");
        // a file has options of its own
        let file = "<geogebra><euclidianView><evSettings gridType=\"2\"/></euclidianView>\
            <construction/></geogebra>";
        wb.load_bytes(file.as_bytes(), "a.xml").unwrap();
        assert_eq!(wb.option_value(Opt::GridType), "2");
        assert_eq!(wb.option_value(Opt::XLabel), "");
        // and may decide those of the program
        let file = "<geogebra><euclidianView><evSettings allowToolTips=\"0\"/></euclidianView>\
            <construction/></geogebra>";
        wb.load_bytes(file.as_bytes(), "a.xml").unwrap();
        assert_eq!(wb.option_value(Opt::Tooltips), "1");
        wb.set_option(Opt::Tooltips, "0").unwrap();
        assert_eq!(wb.option_value(Opt::Tooltips), "0");
        assert!(!Opt::Tooltips.is_set(wb.options()));
    }

    #[test]
    fn damaged_preferences_are_the_programs() {
        let store = Store::new(directory("damaged"));
        std::fs::create_dir_all(store.directory()).unwrap();
        for bytes in [
            "",
            "<geogebra><gui>",
            "\0\0",
            "<!DOCTYPE a [<!ENTITY b \"c\">]><a/>",
        ] {
            for name in [OPTIONS_FILE, DEFAULTS_FILE] {
                std::fs::write(store.directory().join(name), bytes).unwrap();
            }
            assert_eq!(store.load(), Preferences::default(), "{bytes}");
        }
        let long = vec![b' '; MAX_BYTES as usize + 1];
        std::fs::write(store.directory().join(OPTIONS_FILE), long).unwrap();
        assert_eq!(store.load(), Preferences::default());
    }

    #[test]
    fn saved_settings_keep_the_custom_tools_for_a_new_window() {
        let store = Store::new(directory("tools"));
        let mut wb = Workbench::default();
        for line in ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"] {
            wb.run_line(line).unwrap();
        }
        let texts = geo_import::tools::draft::Texts {
            command: "Mid".into(),
            name: "Middle".into(),
            show_in_toolbar: true,
            ..Default::default()
        };
        let owned = |labels: &[&str]| labels.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
        let tool = wb
            .tool_draft()
            .unwrap()
            .create(
                &owned(&["A", "B"]),
                &owned(&["C"]),
                &texts,
                wb.custom_tools(),
            )
            .unwrap();
        wb.add_custom_tool(tool).unwrap();
        store.save(&wb.preferences()).unwrap();
        assert!(store.directory().join(TOOLS_FILE).is_file());

        // `loadXMLPreferences`: the tools are there in a new window
        let mut new = Workbench::default();
        new.set_preferences(store.load());
        new.take_preferred_options();
        assert_eq!(new.custom_tools().len(), 1);
        assert_eq!(new.custom_tools()[0].command, "Mid");
        new.run_line("P = Mid((0, 0), (2, 6))").unwrap();
        let p = new.construction().id("P").unwrap();
        assert_eq!(
            new.construction().value(p),
            geo_kernel::Value::Point { x: 1.0, y: 3.0 }
        );

        // without tools the file goes
        store.save(&Workbench::default().preferences()).unwrap();
        assert!(!store.directory().join(TOOLS_FILE).exists());
        let mut empty = Workbench::default();
        empty.set_preferences(store.load());
        empty.take_preferred_options();
        assert!(empty.custom_tools().is_empty());
    }

    /// `loadXMLPreferences` sets the saved perspective of a new window.
    #[test]
    fn a_new_window_has_the_saved_panels() {
        let store = Store::new(directory("panels"));
        let mut wb = Workbench::default();
        wb.set_perspective("AS").unwrap();
        assert!(wb.arranged().unwrap().is_visible(crate::dock::SPREADSHEET));
        store.save(&wb.preferences()).unwrap();
        let mut new = Workbench::default();
        new.set_preferences(store.load());
        new.take_preferred_options();
        let layout = new.arranged().expect("the saved panels");
        assert!(layout.is_visible(crate::dock::SPREADSHEET));
        assert!(!layout.is_visible(crate::dock::GRAPHICS));
        // and the size of the window
        let mut preferences = wb.preferences();
        set_window_size(&mut preferences, 900, 700);
        store.save(&preferences).unwrap();
        assert_eq!(window_size(&store.load()), Some([900.0, 700.0]));
        // the window of the program keeps only its bars
        let plain = Store::new(directory("panels-plain"));
        plain.save(&Workbench::default().preferences()).unwrap();
        let mut new = Workbench::default();
        new.set_preferences(plain.load());
        new.take_preferred_options();
        assert!(new.arranged().is_none());
        std::fs::remove_dir_all(store.directory()).ok();
        std::fs::remove_dir_all(plain.directory()).ok();
    }

    #[test]
    fn the_second_graphics_view_is_kept_without_its_place() {
        let store = Store::new(directory("second-view"));
        let mut preferences = Workbench::default().preferences();
        let doc = &mut preferences.document;
        assert!(doc.set(
            Section::SecondView,
            "evSettings",
            None,
            "grid",
            Some("true".into())
        ));
        assert!(doc.set(
            Section::SecondView,
            "size",
            None,
            "width",
            Some("640".into())
        ));
        store.save(&preferences).unwrap();
        let loaded = store.load().document;
        assert_eq!(
            loaded.get(Section::SecondView, "evSettings", None, "grid"),
            Some("true")
        );
        assert_eq!(loaded.get(Section::SecondView, "size", None, "width"), None);
        std::fs::remove_dir_all(store.directory()).ok();
    }

    #[test]
    fn every_user_has_a_place_of_their_own() {
        let home = Store::of_user_in(Some(PathBuf::from("/home/u")), false).unwrap();
        assert_eq!(home.directory(), Path::new("/home/u/.geokernel/prefs"));
        let data = Store::of_user_in(Some(PathBuf::from("C:/Users/u/AppData")), true).unwrap();
        assert_eq!(
            data.directory(),
            Path::new("C:/Users/u/AppData/geokernel/prefs")
        );
        assert!(Store::of_user_in(Some(PathBuf::new()), false).is_none());
        assert!(Store::of_user_in(None, true).is_none());
    }
}
