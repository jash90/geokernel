//! Table files opened into the sheet (`CopyPasteCutD.pasteFromURL`).

use super::table::MAX_TABLE_BYTES;
use super::{block_error, BlockError, MAX_IMPORT_CELLS};
use crate::app::App;
use geo_kernel::spreadsheet::Address;
use std::io::Read;
use std::path::Path;

/// Whether the file is opened into the sheet, not as a construction
/// (`DataImportD`). A `.txt` file is left to the construction loader, which
/// opens a script saved under that name.
pub fn is_table_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["csv", "dat"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_TABLE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl App {
    /// Replaces the sheet with the table in the file, as one undo step of
    /// the open construction.
    pub fn import_spreadsheet_file(&mut self, path: &Path) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let result = match read(path) {
            Err(error) => Err(error.to_string()),
            Ok(bytes) if bytes.len() > MAX_TABLE_BYTES => Err(format!(
                "plik jest za duży (najwyżej {} KB)",
                MAX_TABLE_BYTES / 1024
            )),
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                self.import_spreadsheet_table(text)
            }
        };
        self.load_error = result.err().map(|error| format!("{name}: {error}"));
    }

    fn import_spreadsheet_table(&mut self, text: &str) -> Result<(), String> {
        self.reset_tool();
        self.commit_spreadsheet_input();
        self.wb.import_table(text).map_err(|error| match error {
            BlockError::TooLarge => {
                format!("tabela jest za duża (najwyżej {MAX_IMPORT_CELLS} komórek)")
            }
            error => block_error(&error),
        })?;
        self.show_spreadsheet = true;
        self.select_spreadsheet_cell(Address { column: 1, row: 1 });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::is_table_file;
    use std::path::Path;

    #[test]
    fn a_text_file_is_not_taken_for_a_table() {
        assert!(is_table_file(Path::new("data.CSV")));
        assert!(is_table_file(Path::new("data.dat")));
        assert!(!is_table_file(Path::new("script.txt")));
        assert!(!is_table_file(Path::new("figure.ggb")));
    }
}
