//! `<spreadsheetTrace>`: the settings of an object that writes its values
//! into the sheet. Rows and columns count from zero.

use crate::export::ObjectStyle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpreadsheetTrace {
    pub column1: i32,
    pub column2: i32,
    pub row1: i32,
    /// The last row: the limit, or the end of the sheet.
    pub row2: i32,
    /// The row to write next, or -1 when the rows are full.
    pub tracing_row: i32,
    /// The row limit, whether it is on or not.
    pub rows: i32,
    pub header: i32,
    pub column_reset: bool,
    pub row_limit: bool,
    pub show_label: bool,
    pub trace_list: bool,
    /// Copies of the object in place of its values.
    pub copy: bool,
    pub pause: bool,
    /// The moved object was released: the next row starts a new column.
    /// Not saved.
    pub needs_reset: bool,
}

impl Default for SpreadsheetTrace {
    fn default() -> Self {
        Self {
            column1: -1,
            column2: -1,
            row1: -1,
            row2: -1,
            tracing_row: 0,
            rows: 10,
            header: 1,
            column_reset: false,
            row_limit: false,
            show_label: true,
            trace_list: false,
            copy: false,
            pause: false,
            needs_reset: false,
        }
    }
}

impl SpreadsheetTrace {
    pub fn columns(&self) -> std::ops::RangeInclusive<i32> {
        self.column1..=self.column2
    }

    /// The settings a file saved for the object, if they are valid.
    pub fn saved(style: &ObjectStyle) -> Option<Self> {
        let tag = style.preserved.as_deref()?.tag("spreadsheetTrace")?;
        let flag = |name| tag.attr(name) == Some("true");
        if !flag("val") {
            return None;
        }
        let limit = i32::from(geo_kernel::spreadsheet::MAX_ROWS);
        let number = |name| {
            tag.attr(name)
                .and_then(crate::xml::java_int)
                .filter(|n| (-1..=limit).contains(n))
        };
        let trace = Self {
            column1: number("traceColumn1")?,
            column2: number("traceColumn2")?,
            row1: number("traceRow1")?,
            row2: number("traceRow2")?,
            tracing_row: number("tracingRow")?,
            rows: number("numRows")?,
            header: number("headerOffset")?,
            column_reset: flag("doColumnReset"),
            row_limit: flag("doRowLimit"),
            show_label: flag("showLabel"),
            trace_list: flag("showTraceList"),
            copy: flag("doTraceGeoCopy"),
            pause: flag("pause"),
            needs_reset: false,
        };
        (trace.column1 >= 0 && trace.row1 >= 0 && (0..=2).contains(&trace.header)).then_some(trace)
    }

    pub(crate) fn attributes(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![
            ("val", "true".to_owned()),
            ("traceColumn1", self.column1.to_string()),
            ("traceColumn2", self.column2.to_string()),
            ("traceRow1", self.row1.to_string()),
            ("traceRow2", self.row2.to_string()),
            ("tracingRow", self.tracing_row.to_string()),
            ("numRows", self.rows.to_string()),
            ("headerOffset", self.header.to_string()),
            ("doColumnReset", self.column_reset.to_string()),
            ("doRowLimit", self.row_limit.to_string()),
            ("showLabel", self.show_label.to_string()),
            ("showTraceList", self.trace_list.to_string()),
            ("doTraceGeoCopy", self.copy.to_string()),
        ];
        if self.pause {
            out.push(("pause", "true".to_owned()));
        }
        out
    }
}
