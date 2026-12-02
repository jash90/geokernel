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
use geo_import::options::{Options, Window};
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
}

/// A bigger file is not read.
pub const MAX_BYTES: u64 = 1 << 20;

/// The names of the reference's files, which have the same content.
const OPTIONS_FILE: &str = "prefs.xml";
const DEFAULTS_FILE: &str = "defaults.xml";

/// The directory with the preferences.
#[derive(Clone, Debug)]
pub struct Store(PathBuf);

impl Store {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self(directory.into())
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
        write(&self.0.join(DEFAULTS_FILE), defaults.as_bytes())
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
}
