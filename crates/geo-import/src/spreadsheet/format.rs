//! The formats of cells and the layout of the view, for the window to draw.
//!
//! Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
//! commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//!   source/shared/common/src/main/java/org/geogebra/common/spreadsheet/style/CellFormat.java
//!   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
//! Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
//! Licensed by GeoGebra GmbH under the EUPL 1.2.

use std::collections::BTreeMap;

use geo_kernel::spreadsheet::{Address, MAX_COLUMNS, MAX_ROWS};

use super::Setting;

/// The formats kept of one file; a longer map keeps its first ones.
const MAX_FORMATS: usize = 1 << 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellBorders {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

/// A format of a cell, a row or a column. What it leaves out comes from the
/// row, then from the column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellFormat {
    pub align: Option<CellAlign>,
    pub borders: Option<CellBorders>,
    pub background: Option<[u8; 3]>,
    /// Bold and italic.
    pub font: Option<(bool, bool)>,
}

impl CellFormat {
    fn or(self, other: Self) -> Self {
        Self {
            align: self.align.or(other.align),
            borders: self.borders.or(other.borders),
            background: self.background.or(other.background),
            font: self.font.or(other.font),
        }
    }

    fn set(&mut self, token: &str, value: &str) -> Option<()> {
        let number = value.parse::<i64>().ok()?;
        match token {
            "a" => {
                self.align = Some(match number {
                    2 => CellAlign::Left,
                    0 => CellAlign::Center,
                    4 => CellAlign::Right,
                    _ => return None,
                });
            }
            "b" => {
                self.borders = Some(CellBorders {
                    left: number & 1 != 0,
                    top: number & 2 != 0,
                    right: number & 4 != 0,
                    bottom: number & 8 != 0,
                });
            }
            "c" => {
                let [_, r, g, b] = (number as u32).to_be_bytes();
                self.background = Some([r, g, b]);
            }
            "f" => self.font = Some((number & 1 != 0, number & 2 != 0)),
            // the colour of the text is kept; cells draw in the colour of
            // their object
            "t" => {}
            _ => return None,
        }
        Some(())
    }
}

/// Formats by zero-based column and row; -1 stands for all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellFormats(BTreeMap<(i32, i32), CellFormat>);

impl CellFormats {
    pub(super) fn new(map: &str) -> Self {
        let mut formats = BTreeMap::new();
        for ((column, row), types) in parse(map) {
            if !(-1..i32::from(MAX_COLUMNS)).contains(&column)
                || !(-1..i32::from(MAX_ROWS)).contains(&row)
            {
                continue;
            }
            if formats.len() == MAX_FORMATS {
                break;
            }
            let mut format = CellFormat::default();
            for (token, value) in types {
                if format.set(&token, &value).is_none() {
                    break;
                }
            }
            formats.insert((column, row), format);
        }
        Self(formats)
    }

    pub fn get(&self, cell: Address) -> CellFormat {
        let (column, row) = (i32::from(cell.column) - 1, i32::from(cell.row) - 1);
        [(column, row), (-1, row), (column, -1)]
            .iter()
            .filter_map(|key| self.0.get(key))
            .fold(CellFormat::default(), |format, next| format.or(*next))
    }
}

/// The tokens of one cell, in the order the map has them.
type Tokens = Vec<(String, String)>;

/// Entries of a map as they are saved: (column, row) to token and value.
fn parse(map: &str) -> BTreeMap<(i32, i32), Tokens> {
    let mut formats: BTreeMap<(i32, i32), Tokens> = BTreeMap::new();
    if map == "null" {
        return formats;
    }
    for group in map.split(':') {
        let mut fields = group.split(',');
        let (Some(Ok(column)), Some(Ok(row))) = (
            fields.next().map(str::parse::<i32>),
            fields.next().map(str::parse::<i32>),
        ) else {
            continue;
        };
        let entry = formats.entry((column, row)).or_default();
        while let (Some(token), Some(value)) = (fields.next(), fields.next()) {
            entry.push((token.to_owned(), value.to_owned()));
        }
    }
    formats
}

fn write(formats: &BTreeMap<(i32, i32), Tokens>) -> String {
    let mut out = String::new();
    for ((column, row), types) in formats {
        if types.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(':');
        }
        out.push_str(&format!("{column},{row}"));
        for (token, value) in types {
            out.push_str(&format!(",{token},{value}"));
        }
    }
    if out.is_empty() {
        "null".to_owned()
    } else {
        out
    }
}

/// `CellFormat.doSetFormat` for a block of cells: one token of one format
/// type set (or cleared) in every cell of the block.
pub(super) fn set_format(
    map: &str,
    (first_column, first_row, last_column, last_row): (i32, i32, i32, i32),
    token: &str,
    value: Option<&str>,
) -> String {
    let mut formats = parse(map);
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            let types = formats.entry((column, row)).or_default();
            match value {
                Some(value) => match types.iter_mut().find(|(name, _)| name == token) {
                    Some((_, old)) => *old = value.to_owned(),
                    None => types.push((token.to_owned(), value.to_owned())),
                },
                None => types.retain(|(name, _)| name != token),
            }
        }
    }
    write(&formats)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetLayout {
    pub formula_bar: bool,
    pub autocomplete: bool,
    pub column_header: bool,
    pub row_header: bool,
    pub horizontal_bar: bool,
    pub vertical_bar: bool,
    pub special_editor: bool,
    pub tooltips: bool,
    /// Typed input without an equals sign is a number or a text.
    pub equals_required: bool,
}

impl SheetLayout {
    pub const DEFAULT: Self = Self {
        formula_bar: false,
        autocomplete: false,
        column_header: true,
        row_header: true,
        horizontal_bar: true,
        vertical_bar: true,
        special_editor: false,
        tooltips: true,
        equals_required: false,
    };

    /// `handleSpreadsheetLayout`: an attribute that is not there is false.
    pub(super) fn new(layout: Option<&Setting>) -> Self {
        let Some(layout) = layout else {
            return Self::DEFAULT;
        };
        let on = |key| layout.attribute(key) == Some("true");
        Self {
            formula_bar: on("showFormulaBar"),
            autocomplete: on("autoComplete"),
            column_header: on("showColumnHeader"),
            row_header: on("showRowHeader"),
            horizontal_bar: on("showHScrollBar"),
            vertical_bar: on("showVScrollBar"),
            special_editor: on("allowSpecialEditor"),
            tooltips: on("allowToolTips"),
            equals_required: on("equalsRequired"),
        }
    }
}

impl Default for SheetLayout {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(label: &str) -> Address {
        Address::parse(label).unwrap()
    }

    #[test]
    fn a_cell_takes_what_it_leaves_out_from_its_row_then_its_column() {
        let formats = CellFormats::new(
            "0,0,a,0,c,-65536:-1,0,f,3,a,4:0,-1,b,15,f,1:9,9,x,1,a,2:junk:1:-2,0,a,0",
        );
        let a1 = formats.get(at("A1"));
        assert_eq!(a1.align, Some(CellAlign::Center));
        assert_eq!(a1.background, Some([255, 0, 0]));
        assert_eq!(a1.font, Some((true, true)));
        assert!(a1.borders.is_some_and(|b| b.left && b.bottom));
        assert_eq!(formats.get(at("B1")).align, Some(CellAlign::Right));
        assert_eq!(formats.get(at("A7")).font, Some((true, false)));
        assert_eq!(formats.get(at("B2")), CellFormat::default());
        assert_eq!(formats.get(at("J10")), CellFormat::default());
        assert_eq!(CellFormats::new("null"), CellFormats::default());
        assert_eq!(CellFormats::new(""), CellFormats::default());
    }

    #[test]
    fn a_style_bar_format_sets_clears_and_keeps_the_other_tokens() {
        let map = set_format("null", (0, 0, 1, 1), "f", Some("1"));
        let formats = CellFormats::new(&map);
        assert_eq!(formats.get(at("A1")).font, Some((true, false)));
        assert_eq!(formats.get(at("B2")).font, Some((true, false)));
        assert_eq!(formats.get(at("C1")), CellFormat::default());
        // a second token of another type keeps the first
        let map = set_format(&map, (0, 0, 0, 0), "a", Some("2"));
        let formats = CellFormats::new(&map);
        assert_eq!(formats.get(at("A1")).font, Some((true, false)));
        assert_eq!(formats.get(at("A1")).align, Some(CellAlign::Left));
        // clearing one token leaves the other
        let map = set_format(&map, (0, 0, 1, 1), "f", None);
        let formats = CellFormats::new(&map);
        assert_eq!(formats.get(at("A1")).font, None);
        assert_eq!(formats.get(at("A1")).align, Some(CellAlign::Left));
        assert_eq!(set_format(&map, (0, 0, 0, 0), "a", None), "null");
    }
}
