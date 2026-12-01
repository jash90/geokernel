// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java (addToFileList)
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/GeoGebraPreferencesD.java (loadFileList, saveFileList)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The files that were opened or saved last, the newest first.

use crate::preferences::{self, Store};
use std::io;
use std::path::{Path, PathBuf};

/// The length of the list (`MAX_RECENT_FILES`).
pub const MAX_FILES: usize = 8;

const FILE: &str = "recent.txt";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recent(Vec<PathBuf>);

impl Recent {
    pub fn files(&self) -> &[PathBuf] {
        &self.0
    }

    /// Puts a file that exists in front. Returns whether the list changed.
    pub fn add(&mut self, path: &Path) -> bool {
        let Ok(path) = path.canonicalize() else {
            return false;
        };
        if self.0.first() == Some(&path) {
            return false;
        }
        self.0.retain(|file| *file != path);
        self.0.insert(0, path);
        self.0.truncate(MAX_FILES);
        true
    }

    /// The saved list without the files that are gone.
    pub fn load(store: &Store) -> Recent {
        let mut recent = Recent::default();
        let text = preferences::read(&store.directory().join(FILE)).unwrap_or_default();
        for line in text.lines().take(MAX_FILES).filter(|line| !line.is_empty()) {
            let path = PathBuf::from(line);
            if path.exists() && !recent.0.contains(&path) {
                recent.0.push(path);
            }
        }
        recent
    }

    /// One path a line; a path a line cannot hold is left out.
    pub fn save(&self, store: &Store) -> io::Result<()> {
        std::fs::create_dir_all(store.directory())?;
        let mut text = String::new();
        for path in &self.0 {
            let Some(path) = path.to_str().filter(|p| !p.contains(['\n', '\r'])) else {
                continue;
            };
            text.push_str(path);
            text.push('\n');
        }
        preferences::write(&store.directory().join(FILE), text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_short_ordered_and_without_files_that_are_gone() {
        let dir = std::env::temp_dir().join(format!("geokernel-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let file = |n: usize| dir.join(format!("{n}.ggb"));
        let store = Store::new(dir.join("preferences"));
        let mut recent = Recent::load(&store);
        assert!(recent.files().is_empty());
        assert!(!recent.add(&file(0)), "the file is missing");
        for n in 0..10 {
            std::fs::write(file(n), "").unwrap();
            assert!(recent.add(&file(n)));
        }
        let newest: Vec<_> = (2..10).rev().map(file).collect();
        assert_eq!(recent.files(), newest);
        assert!(!recent.add(&file(9)), "it is in front already");
        assert!(recent.add(&file(5)));
        assert_eq!(recent.files()[..3], [file(5), file(9), file(8)]);
        assert_eq!(recent.files().len(), MAX_FILES);
        recent.save(&store).unwrap();
        assert_eq!(Recent::load(&store), recent);
        std::fs::remove_file(file(9)).unwrap();
        assert_eq!(Recent::load(&store).files()[..2], [file(5), file(8)]);
        assert_eq!(recent.files()[1], file(9), "the menu keeps it until then");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
