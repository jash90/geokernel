//! Cell formats that move with inserted and deleted rows and columns.
//!
//! Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
//! commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//!   source/shared/common/src/main/java/org/geogebra/common/spreadsheet/style/CellFormat.java
//! Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
//! Licensed by GeoGebra GmbH under the EUPL 1.2.

use std::collections::BTreeMap;

/// Where `CellFormat.shiftFormats` moves the formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShiftDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Formats by (column, row), each a map of format token to value: one map
/// per format type in the reference, so a move overwrites only the types
/// the moved cell has.
type Formats = BTreeMap<(i32, i32), BTreeMap<String, String>>;

fn parse(map: &str) -> Formats {
    let mut formats = Formats::new();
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
            entry.insert(token.to_owned(), value.to_owned());
        }
    }
    formats.retain(|_, types| !types.is_empty());
    formats
}

fn write(formats: &Formats) -> String {
    let mut out = String::new();
    for ((column, row), types) in formats {
        if !out.is_empty() {
            out.push(':');
        }
        out.push_str(&format!("{column},{row}"));
        for (token, value) in types {
            out.push_str(&format!(",{token},{value}"));
        }
    }
    out
}

/// `put(to, remove(from))` in every format type.
fn put(formats: &mut Formats, from: (i32, i32), to: (i32, i32)) {
    if let Some(moved) = formats.remove(&from) {
        formats.entry(to).or_default().extend(moved);
    }
}

/// The keys of `formats` that `wanted` takes, in the order `order` sorts
/// them: the visiting order of the loops of the reference.
fn keys(
    formats: &Formats,
    wanted: impl Fn(i32, i32) -> bool,
    order: impl Fn(&(i32, i32)) -> (i32, i32),
) -> Vec<(i32, i32)> {
    let mut keys: Vec<_> = formats
        .keys()
        .copied()
        .filter(|&(c, r)| wanted(c, r))
        .collect();
    keys.sort_by_key(order);
    keys
}

/// `CellFormat.shiftFormats` on a saved format map. `extent` holds
/// `highestIndexColumn` and `highestIndexRow`, which only grow when a
/// format is set in the view and move with every shift; a map read from a
/// file leaves them at 0.
pub(crate) fn shift_map(
    map: &str,
    extent: &mut (i32, i32),
    start: i32,
    amount: i32,
    direction: ShiftDirection,
) -> String {
    if start - amount < 0 {
        return map.to_owned();
    }
    let mut formats = parse(map);
    let (high_column, high_row) = *extent;
    if !formats.is_empty() {
        match direction {
            ShiftDirection::Up => {
                let cleared = start - amount;
                formats.retain(|&(c, r), _| {
                    !(r == cleared && (c == -1 || (0..=high_column).contains(&c)))
                });
                for (c, r) in keys(
                    &formats,
                    |c, r| c == -1 && (start..=high_row).contains(&r),
                    |&(_, r)| (r, 0),
                ) {
                    put(&mut formats, (c, r), (c, r - amount));
                }
                let cells =
                    |c, r| (0..=high_column).contains(&c) && (start..=high_row).contains(&r);
                for (c, r) in keys(&formats, cells, |&(c, r)| (r, c)) {
                    put(&mut formats, (c, r), (c, r - amount));
                }
            }
            ShiftDirection::Down => {
                for (c, r) in keys(
                    &formats,
                    |c, r| c == -1 && (start..=high_row).contains(&r),
                    |&(_, r)| (-r, 0),
                ) {
                    put(&mut formats, (c, r), (c, r + amount));
                }
                let cells =
                    |c, r| (0..=high_column).contains(&c) && (start..=high_row).contains(&r);
                for (c, r) in keys(&formats, cells, |&(c, r)| (-r, c)) {
                    put(&mut formats, (c, r), (c, r + amount));
                }
            }
            ShiftDirection::Left => {
                let cleared = start - amount;
                formats.retain(|&(c, r), _| {
                    !(c == cleared && (r == -1 || (0..=high_row).contains(&r)))
                });
                for (c, r) in keys(
                    &formats,
                    |c, r| r == -1 && (start..=high_column).contains(&c),
                    |&(c, _)| (c, 0),
                ) {
                    put(&mut formats, (c, r), (c - amount, r));
                }
                let cells =
                    |c, r| (start..=high_column).contains(&c) && (0..=high_row).contains(&r);
                for (c, r) in keys(&formats, cells, |&(c, r)| (c, r)) {
                    put(&mut formats, (c, r), (c - amount, r));
                }
            }
            ShiftDirection::Right => {
                for (c, r) in keys(
                    &formats,
                    |c, r| r == -1 && (start..=high_column).contains(&c),
                    |&(c, _)| (-c, 0),
                ) {
                    put(&mut formats, (c, r), (c + amount, r));
                }
                let cells =
                    |c, r| (start..=high_column).contains(&c) && (0..=high_row).contains(&r);
                for (c, r) in keys(&formats, cells, |&(c, r)| (-c, r)) {
                    put(&mut formats, (c, r), (c + amount, r));
                }
            }
        }
    }
    match direction {
        ShiftDirection::Left => extent.0 -= amount,
        ShiftDirection::Right => extent.0 += amount,
        ShiftDirection::Up => extent.1 -= amount,
        ShiftDirection::Down => extent.1 += amount,
    }
    write(&formats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_read_from_a_file_move_only_within_the_extent() {
        // a map read from a file: the extent is (0, 0)
        let mut extent = (0, 0);
        let map = "0,0,a,0:0,3,c,-65536:-1,3,f,1";
        // inserting a row above row 2 moves nothing beyond row 0
        let shifted = shift_map(map, &mut extent, 1, 1, ShiftDirection::Down);
        assert_eq!(shifted, "-1,3,f,1:0,0,a,0:0,3,c,-65536");
        assert_eq!(extent, (0, 1));
        // deleting row 4 (index 3) clears that row's formats first
        let shifted = shift_map(&shifted, &mut extent, 4, 1, ShiftDirection::Up);
        assert_eq!(shifted, "0,0,a,0");
        assert_eq!(extent, (0, 0));
        // nothing moves when the shift would start before the first row
        assert_eq!(shift_map(map, &mut extent, 0, 1, ShiftDirection::Down), map);
    }

    #[test]
    fn a_move_overwrites_only_the_types_the_moved_cell_has() {
        let mut extent = (3, 5);
        let shifted = shift_map(
            "0,1,a,0:0,2,c,5:0,3,a,4",
            &mut extent,
            3,
            2,
            ShiftDirection::Up,
        );
        // row 1 is cleared, row 3 moves into it; row 2 keeps its colour
        assert_eq!(shifted, "0,1,a,4:0,2,c,5");
        assert_eq!(extent, (3, 3));
    }
}
