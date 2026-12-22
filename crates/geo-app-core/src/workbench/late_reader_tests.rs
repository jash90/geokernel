//! What reads the name of an output before or after the output gets it: a
//! rebuild of the document changes no value, no kind and no definition.

use super::Workbench;
use geo_kernel::spreadsheet::Address;

/// The input of a cell follows a rename as the cell itself does: a text does
/// not.
#[test]
fn a_saved_cell_input_follows_a_rename_only_as_a_formula() {
    let mut wb = Workbench::from_script("k = 3").unwrap();
    for (cell, input) in [
        ("E1", "k value"),
        ("E2", "=k + 1"),
        ("E3", "\"k\""),
        ("E4", "k + 1"),
    ] {
        wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
            .unwrap();
    }
    let bytes = wb.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_bytes(&bytes, "cells.ggb").unwrap();
    let shown = |wb: &Workbench, cell: &str| {
        let (c, cell) = (wb.construction(), Address::parse(cell).unwrap());
        let input = c.spreadsheet_input(cell).unwrap().into_owned();
        (input, c.spreadsheet_display(cell))
    };
    for mut wb in [wb, opened] {
        let texts = ["E1", "E3"].map(|cell| shown(&wb, cell));
        assert_eq!(texts[0].0, "k value");
        wb.rename_object("k", "m").unwrap();
        assert_eq!(["E1", "E3"].map(|cell| shown(&wb, cell)), texts);
        assert_eq!(shown(&wb, "E2"), ("=m + 1".to_owned(), "4".to_owned()));
        assert_eq!(shown(&wb, "E4"), ("m + 1".to_owned(), "4".to_owned()));
    }
}
