//! Spreadsheet settings in GeoGebra's XML and editor inputs in the archive.

use std::collections::BTreeMap;
use std::sync::Arc;

use geo_kernel::spreadsheet::{Address, MAX_COLUMNS, MAX_ROWS};

mod format;
mod format_shift;
pub use format::{CellAlign, CellBorders, CellFormat, CellFormats, SheetLayout};
pub use format_shift::ShiftDirection;

pub(crate) const METADATA_FILE: &str = "geokernel_spreadsheet.xml";
pub(crate) const MAX_METADATA_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct SpreadsheetView {
    pub visible: Option<bool>,
    pub(crate) settings: Vec<Setting>,
    pub(crate) grid: SpreadsheetGrid,
    /// `highestIndexColumn` and `highestIndexRow` of the cell formats.
    format_extent: (i32, i32),
    /// The largest cell of the construction, which the grid shows even
    /// beyond the saved dimensions (`SpreadsheetViewD.update`).
    data_extent: (u16, u16),
}

/// What the file holds; the extent the construction grew the grid to is
/// display state and does not make two views different.
impl PartialEq for SpreadsheetView {
    fn eq(&self, other: &Self) -> bool {
        self.visible == other.visible
            && self.settings == other.settings
            && self.grid == other.grid
            && self.format_extent == other.format_extent
    }
}

impl Eq for SpreadsheetView {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Setting {
    pub name: &'static str,
    pub attributes: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpreadsheetGrid {
    pub show_lines: bool,
    pub layout: SheetLayout,
    pub formats: Option<CellFormats>,
    pub columns: CellAxis,
    pub rows: CellAxis,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellAxis {
    cell_size: u16,
    count: u16,
    edges: Option<Arc<[u32]>>,
}

impl SpreadsheetGrid {
    pub const DEFAULT: Self = Self {
        show_lines: true,
        layout: SheetLayout::DEFAULT,
        formats: None,
        columns: CellAxis {
            cell_size: 74,
            count: MAX_COLUMNS,
            edges: None,
        },
        rows: CellAxis {
            cell_size: 24,
            count: MAX_ROWS,
            edges: None,
        },
    };
}

impl Default for SpreadsheetGrid {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl CellAxis {
    /// The number of cells on this axis.
    pub fn count(&self) -> u16 {
        self.count
    }

    /// Position of the edge after `index` cells, measured from the first cell.
    pub fn edge(&self, index: u16) -> f32 {
        let index = index.min(self.count);
        self.edges
            .as_deref()
            .map_or(u32::from(index) * u32::from(self.cell_size), |edges| {
                edges[usize::from(index)]
            }) as f32
    }

    /// One-based index of the cell at an offset from the first cell.
    pub fn cell_at(&self, position: f32) -> u16 {
        let position = position.max(0.0) as u32;
        match &self.edges {
            Some(edges) => (edges.partition_point(|&edge| edge <= position) as u16).min(self.count),
            None => (position / u32::from(self.cell_size) + 1).min(u32::from(self.count)) as u16,
        }
    }

    fn new(
        default: Self,
        preferred: Option<u16>,
        settings: &[Setting],
        tag: &str,
        dimension: &str,
        minimum: u16,
        maximum: u16,
    ) -> Self {
        // Each positive minimum bounds the number of widgets per frame,
        // including with extreme dimensions in a file.
        let cell_size = preferred.unwrap_or(default.cell_size).max(minimum);
        let mut sizes = None;
        for setting in settings.iter().filter(|setting| setting.name == tag) {
            let index = setting
                .attribute("id")
                .and_then(|id| id.parse::<u16>().ok());
            let size = setting
                .attribute(dimension)
                .and_then(|size| size.parse::<f64>().ok())
                .filter(|size| size.is_finite() && *size > 0.0);
            if let (Some(index), Some(size)) = (index.filter(|&i| i < maximum), size) {
                sizes.get_or_insert_with(|| vec![cell_size; usize::from(maximum)])
                    [usize::from(index)] = (size.round() as u16).max(minimum);
            }
        }
        let edges = sizes.map(|sizes| {
            let mut edge = 0;
            std::iter::once(0)
                .chain(sizes.into_iter().map(|size| {
                    edge += u32::from(size);
                    edge
                }))
                .collect()
        });
        Self {
            cell_size,
            edges,
            ..default
        }
    }
}

impl Setting {
    fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.as_str())
    }

    fn set_attribute(&mut self, key: &'static str, value: String) {
        match self.attributes.iter_mut().find(|(name, _)| *name == key) {
            Some((_, old)) => *old = value,
            None => self.attributes.push((key, value)),
        }
    }
}

impl SpreadsheetView {
    pub fn grid(&self) -> &SpreadsheetGrid {
        &self.grid
    }

    /// Updates the layout controls while retaining selection, formatting and dimensions.
    pub fn set_layout_options(&mut self, options: Option<&crate::options::Tag>) {
        self.settings.retain(|setting| setting.name != "layout");
        if let Some(tag) = options {
            self.settings.push(Setting {
                name: "layout",
                attributes: LAYOUT_ATTRIBUTES
                    .iter()
                    .filter_map(|&key| Some((key, tag.get(key)?.to_owned())))
                    .collect(),
            });
        }
        self.prepare_layout();
    }

    /// `CellFormat.shiftFormats` after rows or columns were inserted or
    /// deleted; `start` is zero-based.
    pub fn shift_formats(&mut self, start: i32, amount: i32, direction: ShiftDirection) {
        let setting = self
            .settings
            .iter_mut()
            .find(|setting| setting.name == "spreadsheetCellFormat");
        let map = setting.and_then(|setting| {
            setting
                .attributes
                .iter_mut()
                .find(|(name, _)| *name == "formatMap")
        });
        match map {
            Some((_, map)) if map != "null" => {
                *map =
                    format_shift::shift_map(map, &mut self.format_extent, start, amount, direction);
                self.prepare_grid();
            }
            _ => {
                format_shift::shift_map("", &mut self.format_extent, start, amount, direction);
            }
        }
    }

    fn prepare_layout(&mut self) {
        let layout = self.settings.iter().rfind(|tag| tag.name == "layout");
        self.grid.show_lines =
            layout.is_none_or(|layout| layout.attribute("showGrid") == Some("true"));
        self.grid.layout = SheetLayout::new(layout);
    }

    pub(crate) fn prepare_grid(&mut self) {
        self.prepare_layout();
        self.grid.formats = self
            .attribute("spreadsheetCellFormat", "formatMap")
            .map(CellFormats::new);
        let [width, height] = self.preferred_cell_size();
        let default = SpreadsheetGrid::DEFAULT;
        self.grid.columns = CellAxis::new(
            default.columns,
            width,
            &self.settings,
            "spreadsheetColumn",
            "width",
            32,
            MAX_COLUMNS,
        );
        self.grid.rows = CellAxis::new(
            default.rows,
            height,
            &self.settings,
            "spreadsheetRow",
            "height",
            16,
            MAX_ROWS,
        );
        let [rows, columns] = self.dimensions();
        let (data_rows, data_columns) = self.data_extent;
        self.grid.columns.count = columns.max(data_columns).min(MAX_COLUMNS);
        self.grid.rows.count = rows.max(data_rows).min(MAX_ROWS);
    }

    /// The number of rows and columns of the sheet (`dimensions`), with the
    /// reference's defaults.
    pub fn dimensions(&self) -> [u16; 2] {
        let read = |key| {
            self.attribute("dimensions", key)
                .and_then(|value| value.parse::<u16>().ok())
                .filter(|value| *value > 0)
        };
        [read("rows").unwrap_or(100), read("columns").unwrap_or(26)]
    }

    /// The saved size of the view in pixels (`size@width @height`).
    pub fn size(&self) -> [Option<u16>; 2] {
        ["width", "height"].map(|key| {
            self.attribute("size", key)
                .and_then(|value| value.parse::<u16>().ok())
                .filter(|value| *value > 0)
        })
    }

    /// Dimensions as read by the legacy split layout.
    pub(crate) fn preferred_size(&self) -> Option<[i32; 2]> {
        let dimension = |key| crate::xml::java_int(self.attribute("size", key)?);
        Some([dimension("width")?, dimension("height")?])
    }

    /// The saved scroll offsets (`selection@hScroll @vScroll`).
    pub fn scroll(&self) -> [u32; 2] {
        ["hScroll", "vScroll"].map(|key| {
            self.attribute("selection", key)
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0)
        })
    }

    /// Stores the scroll offsets in the selection tag
    /// (`SpreadsheetSettings.setHScrollBalValue`). Zero offsets are left out,
    /// and a selection tag with nothing left goes away.
    pub fn set_scroll(&mut self, x: u32, y: u32) {
        if self.scroll() == [x, y] {
            return;
        }
        if x == 0 && y == 0 {
            let Some(at) = self
                .settings
                .iter()
                .position(|setting| setting.name == "selection")
            else {
                return;
            };
            let setting = &mut self.settings[at];
            setting
                .attributes
                .retain(|(name, _)| !matches!(*name, "hScroll" | "vScroll"));
            if setting.attributes.is_empty() {
                self.settings.remove(at);
            }
            return;
        }
        let selection = self.setting_mut("selection", &[]);
        for (key, value) in [("hScroll", x), ("vScroll", y)] {
            if value == 0 {
                selection.attributes.retain(|(name, _)| *name != key);
            } else {
                selection.set_attribute(key, value.to_string());
            }
        }
    }

    /// Shows the grid up to the cell: the dimensions grow with the data.
    pub fn grow_to(&mut self, address: Address) {
        let (row, column) = (address.row, address.column);
        if row <= self.data_extent.0 && column <= self.data_extent.1 {
            return;
        }
        self.data_extent = (self.data_extent.0.max(row), self.data_extent.1.max(column));
        self.prepare_grid();
    }

    /// Sets the width of one column or the height of one row, in pixels
    /// (`SpreadsheetSettings.addWidth`, `addHeight`).
    pub fn set_cell_size(&mut self, column: bool, index: u16, size: u16) {
        let (tag, dimension) = if column {
            ("spreadsheetColumn", "width")
        } else {
            ("spreadsheetRow", "height")
        };
        let id = index.to_string();
        let mut found = false;
        for setting in self
            .settings
            .iter_mut()
            .filter(|setting| setting.name == tag && setting.attribute("id") == Some(id.as_str()))
        {
            setting.set_attribute(dimension, size.to_string());
            found = true;
        }
        if !found {
            let mut setting = Setting {
                name: tag,
                attributes: vec![("id", id)],
            };
            setting.set_attribute(dimension, size.to_string());
            self.settings.push(setting);
        }
        self.prepare_grid();
    }

    /// Sets or clears one format of a block of cells (`CellFormat.setFormat`).
    /// The token is the one of the saved map: `a` alignment, `b` borders,
    /// `c` background, `f` font.
    pub fn set_cell_format(
        &mut self,
        first: Address,
        last: Address,
        token: &str,
        value: Option<&str>,
    ) {
        let (first_column, first_row) = (i32::from(first.column) - 1, i32::from(first.row) - 1);
        let (last_column, last_row) = (i32::from(last.column) - 1, i32::from(last.row) - 1);
        let setting = self.setting_mut("spreadsheetCellFormat", &[]);
        let map = setting
            .attributes
            .iter()
            .find(|(name, _)| *name == "formatMap")
            .map_or_else(|| "null".to_owned(), |(_, value)| value.clone());
        let map = format::set_format(
            &map,
            (first_column, first_row, last_column, last_row),
            token,
            value,
        );
        setting.set_attribute("formatMap", map);
        self.format_extent = (
            self.format_extent.0.max(last_column),
            self.format_extent.1.max(last_row),
        );
        self.prepare_grid();
    }

    /// The format the grid draws for a cell.
    pub fn cell_format(&self, cell: Address) -> CellFormat {
        self.grid
            .formats
            .as_ref()
            .map_or_else(CellFormat::default, |formats| formats.get(cell))
    }

    /// One setting of `name`, its attributes matching `keys`, created if missing.
    fn setting_mut(&mut self, name: &'static str, keys: &[(&'static str, String)]) -> &mut Setting {
        let at = self.settings.iter().position(|setting| {
            setting.name == name
                && keys
                    .iter()
                    .all(|(key, value)| setting.attribute(key) == Some(value))
        });
        let at = match at {
            Some(at) => at,
            None => {
                self.settings.push(Setting {
                    name,
                    attributes: keys.to_vec(),
                });
                self.settings.len() - 1
            }
        };
        &mut self.settings[at]
    }

    pub fn selected(&self) -> Option<Address> {
        self.settings.iter().find(|tag| tag.name == "selection")?;
        let row = self
            .attribute("selection", "row")
            .unwrap_or("0")
            .parse::<u16>()
            .ok()?;
        let column = self
            .attribute("selection", "column")
            .unwrap_or("0")
            .parse::<u16>()
            .ok()?;
        Address::new(column.checked_add(1)?, row.checked_add(1)?)
    }

    pub fn set_selected(&mut self, cell: Address) {
        let index = self.settings.iter().position(|tag| tag.name == "selection");
        let tag = match index {
            Some(index) => &mut self.settings[index],
            None => {
                self.settings.push(Setting {
                    name: "selection",
                    attributes: vec![("hScroll", "0".into()), ("vScroll", "0".into())],
                });
                self.settings.last_mut().expect("added selection")
            }
        };
        tag.attributes
            .retain(|(key, _)| !matches!(*key, "row" | "column"));
        tag.attributes.extend([
            ("row", cell.row.saturating_sub(1).to_string()),
            ("column", cell.column.saturating_sub(1).to_string()),
        ]);
    }

    pub fn preferred_cell_size(&self) -> [Option<u16>; 2] {
        ["width", "height"].map(|key| self.attribute("prefCellSize", key)?.parse().ok())
    }

    fn attribute(&self, tag: &str, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|setting| setting.name == tag)?
            .attribute(key)
    }
}

pub(crate) type Cells = BTreeMap<Address, String>;

pub(crate) const LAYOUT_ATTRIBUTES: &[&str] = &[
    "showFormulaBar",
    "showGrid",
    "showColumnHeader",
    "showRowHeader",
    "showHScrollBar",
    "showVScrollBar",
    "allowSpecialEditor",
    "allowToolTips",
    "equalsRequired",
    "autoComplete",
];

pub(crate) fn setting(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match name {
        "size" => ("size", &["width", "height"]),
        "prefCellSize" => ("prefCellSize", &["width", "height"]),
        "dimensions" => ("dimensions", &["rows", "columns"]),
        "spreadsheetColumn" => ("spreadsheetColumn", &["id", "width"]),
        "spreadsheetRow" => ("spreadsheetRow", &["id", "height"]),
        "selection" => ("selection", &["hScroll", "vScroll", "column", "row"]),
        "spreadsheetCellFormat" => ("spreadsheetCellFormat", &["formatMap"]),
        "layout" => ("layout", LAYOUT_ATTRIBUTES),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use geo_kernel::spreadsheet::Address;

    #[test]
    fn tiny_saved_dimensions_have_a_visible_cell_bound() {
        let doc = crate::xml::parse(
            r#"<geogebra><spreadsheetView>
            <dimensions rows="9999" columns="9999"/>
            <prefCellSize width="1" height="1"/>
            <spreadsheetColumn id="0" width="2"/>
            <spreadsheetRow id="0" height="2"/>
            </spreadsheetView><construction/></geogebra>"#,
        )
        .unwrap();
        let sheet = doc.spreadsheet_view.unwrap();
        let grid = sheet.grid();
        assert_eq!(grid.columns.edge(2), 64.0);
        assert_eq!(grid.rows.edge(2), 32.0);
        assert_eq!(grid.columns.cell_at(1400.0), 44);
        assert_eq!(grid.rows.cell_at(900.0), 57);
    }

    #[test]
    fn the_sheet_spans_its_dimensions_and_the_saved_size_is_kept() {
        let doc = crate::xml::parse(
            r#"<geogebra><spreadsheetView>
            <dimensions rows="36" columns="18"/>
            <size width="420" height="300"/>
            <selection hScroll="12" vScroll="34" column="4" row="6"/>
            </spreadsheetView><construction/></geogebra>"#,
        )
        .unwrap();
        let sheet = doc.spreadsheet_view.unwrap();
        assert_eq!(sheet.dimensions(), [36, 18]);
        assert_eq!(sheet.size(), [Some(420), Some(300)]);
        assert_eq!(sheet.scroll(), [12, 34]);
        assert_eq!(sheet.grid().columns.edge(9999), 18.0 * 74.0);
        assert_eq!(sheet.grid().rows.edge(9999), 36.0 * 24.0);
        assert_eq!(sheet.selected(), Some(Address { column: 5, row: 7 }));
        let defaults =
            crate::xml::parse(r#"<geogebra><spreadsheetView/><construction/></geogebra>"#)
                .unwrap()
                .spreadsheet_view
                .unwrap();
        assert_eq!(defaults.dimensions(), [100, 26]);
        assert_eq!(defaults.grid().columns.count(), 26);
    }
}
